//! The connection: TCP with its own connect timeout, the SSH handshake with the host-key check, the password login and
//! the SFTP session, each step limited in time; and the clean close.

use std::future::Future;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, Handle};
use russh::keys::PublicKeyOrCertificate;
use russh::{Channel, ChannelMsg, Disconnect};
use russh_sftp::client::SftpSession;

use super::errors::{key_verdict, opening_error, sftp_error, ssh_error, tcp_error};
use crate::{HostKey, Password, Target, UploadError, check_key};

/// How long the session may be silent before russh ends it.
const INACTIVITY: Duration = Duration::from_secs(30);

/// How long the close waits for the session to send its goodbye and end.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// A logged-in connection and its SFTP session.
pub(super) struct Connection {
    pub(super) handle: Handle<KeyCheck>,
    pub(super) sftp: SftpSession,
}

/// Connects to `target`, checks the server's key against `trusted` (a key that is not trusted ends the connection
/// before the password is sent), logs in and opens the SFTP session; each step and each later SFTP call is limited to
/// `timeout`.
pub(super) async fn open(
    target: &Target,
    password: &Password,
    trusted: Option<&HostKey>,
    timeout: Duration,
) -> Result<Connection, UploadError> {
    let stream = tcp_connect(&target.host, target.port, timeout)?;
    stream.set_nonblocking(true).map_err(|error| tcp_error(&error))?;
    let stream = tokio::net::TcpStream::from_std(stream).map_err(|error| tcp_error(&error))?;
    let checker = KeyCheck {
        trusted: trusted.cloned(),
    };
    let mut handle = match within(timeout, client::connect_stream(config(), stream, checker)).await? {
        Ok(handle) => handle,
        Err(Refusal::Refused(error)) => return Err(error),
        Err(Refusal::Ssh(error)) => return Err(ssh_error(&error)),
    };
    if let Err(error) = login(&mut handle, target, password, timeout).await {
        goodbye(handle).await;
        return Err(error);
    }
    match open_sftp(&handle, timeout).await {
        Ok(sftp) => Ok(Connection { handle, sftp }),
        Err(error) => {
            goodbye(handle).await;
            Err(error)
        }
    }
}

impl Connection {
    /// Closes the SFTP session (its channel gets EOF and the server closes it) and ends the connection with a
    /// disconnect.
    pub(super) async fn close(self) {
        // Dropping the session ends its writer, which closes the channel's write half: the server gets EOF. (Its
        // `close()` would send the same EOF; the tests cannot tell the two apart.)
        drop(self.sftp);
        // Lets the writer send its EOF before the disconnect goes out.
        tokio::task::yield_now().await;
        goodbye(self.handle).await;
    }
}

/// Sends the disconnect and waits until the session has sent it and ended, both within [`CLOSE_WAIT`].
async fn goodbye(handle: Handle<KeyCheck>) {
    let _ = tokio::time::timeout(CLOSE_WAIT, async {
        let _ = handle.disconnect(Disconnect::ByApplication, "bye", "").await;
        let _ = handle.await;
    })
    .await;
}

/// russh's defaults, with the session ended after 30 s without a packet from the server.
fn config() -> Arc<client::Config> {
    Arc::new(client::Config {
        inactivity_timeout: Some(INACTIVITY),
        ..Default::default()
    })
}

/// `step` within `timeout`, or [`UploadError::Timeout`].
async fn within<T>(timeout: Duration, step: impl Future<Output = T>) -> Result<T, UploadError> {
    tokio::time::timeout(timeout, step)
        .await
        .map_err(|_| UploadError::Timeout)
}

/// Connects to each address of `host` in turn, each within `timeout`; the last address's error if none answers.
fn tcp_connect(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, UploadError> {
    let addresses = (host, port).to_socket_addrs().map_err(|error| tcp_error(&error))?;
    let mut last = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => return Ok(stream),
            Err(error) => last = Some(error),
        }
    }
    Err(last.map_or_else(
        || UploadError::Unreachable {
            detail: format!("{host}: no address"),
        },
        |error| tcp_error(&error),
    ))
}

async fn login(
    handle: &mut Handle<KeyCheck>,
    target: &Target,
    password: &Password,
    timeout: Duration,
) -> Result<(), UploadError> {
    let result = within(
        timeout,
        handle.authenticate_password(target.user.as_str(), password.expose()),
    )
    .await?
    .map_err(|error| ssh_error(&error))?;
    if result.success() {
        Ok(())
    } else {
        Err(UploadError::LoginRefused)
    }
}

/// Opens the SFTP channel and session, each SFTP call limited to `timeout` in whole seconds (at least one).
async fn open_sftp(handle: &Handle<KeyCheck>, timeout: Duration) -> Result<SftpSession, UploadError> {
    let mut channel = within(timeout, handle.channel_open_session())
        .await?
        .map_err(|error| ssh_error(&error))?;
    within(timeout, channel.request_subsystem(true, "sftp"))
        .await?
        .map_err(|error| ssh_error(&error))?;
    within(timeout, subsystem_reply(&mut channel)).await??;
    let config = russh_sftp::client::Config {
        request_timeout_secs: timeout.as_secs().max(1),
        ..Default::default()
    };
    within(timeout, SftpSession::new_with_config(channel.into_stream(), config))
        .await?
        .map_err(|error| opening_error(&sftp_error(&error, handle.is_closed())))
}

/// The server's answer to the request for the SFTP subsystem.
async fn subsystem_reply(channel: &mut Channel<client::Msg>) -> Result<(), UploadError> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => {
                return Err(UploadError::Other {
                    detail: "the server refused SFTP".to_string(),
                });
            }
            None => {
                return Err(UploadError::Unreachable {
                    detail: "the channel closed".to_string(),
                });
            }
            Some(_) => {}
        }
    }
}

/// The handshake's host-key check: only the trusted key goes on to the login.
pub(super) struct KeyCheck {
    trusted: Option<HostKey>,
}

/// Why the handshake ended: the key was not trusted (with the error to report), or russh failed.
#[derive(Debug)]
pub(super) enum Refusal {
    Refused(UploadError),
    Ssh(russh::Error),
}

impl From<russh::Error> for Refusal {
    fn from(error: russh::Error) -> Self {
        Self::Ssh(error)
    }
}

impl KeyCheck {
    /// Whether the offered key is the trusted one; otherwise the error to report, which ends the handshake.
    fn verdict(&self, key: &PublicKeyOrCertificate) -> Result<bool, Refusal> {
        // A certificate comes only when the client asks for one, which this one never does.
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Ok(false);
        };
        let offered = HostKey::of(key).map_err(|error| {
            Refusal::Refused(UploadError::Other {
                detail: error.to_string(),
            })
        })?;
        key_verdict(check_key(self.trusted.as_ref(), &offered)).map_err(Refusal::Refused)?;
        Ok(true)
    }
}

impl client::Handler for KeyCheck {
    type Error = Refusal;

    fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> impl Future<Output = Result<bool, Refusal>> + Send {
        std::future::ready(self.verdict(key))
    }
}

#[cfg(test)]
mod tests;
