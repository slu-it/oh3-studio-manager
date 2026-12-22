//! The connection: TCP with its own connect timeout, the SSH handshake with the host-key check, the password login and
//! the SFTP session, each step limited in time; and the clean close.

use std::future::Future;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, Handle};
use russh::keys::PublicKeyOrCertificate;
use russh::{Channel, ChannelMsg, ChannelReadHalf, Disconnect};
use russh_sftp::client::SftpSession;
use tokio::io::{AsyncWriteExt, DuplexStream};
use tokio::task::JoinHandle;

use super::errors::{key_verdict, opening_error, sftp_error, ssh_error, tcp_error};
use crate::{HostKey, Password, Target, UploadError, check_key};

/// How long the session may be silent before russh ends it.
const INACTIVITY: Duration = Duration::from_secs(30);

/// How long the goodbye waits for the session to send it and end.
const GOODBYE_WAIT: Duration = Duration::from_secs(2);

/// How many of the server's bytes wait between the channel and the SFTP session.
const READ_BUFFER: usize = 65_536;

/// A logged-in connection and its SFTP session.
pub(super) struct Connection {
    pub(super) handle: Handle<KeyCheck>,
    pub(super) sftp: SftpSession,
    /// Reads the SFTP channel ([`read_channel`]); ends once the server has closed it or the SSH session has ended.
    channel: JoinHandle<()>,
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
        Ok((sftp, channel)) => Ok(Connection { handle, sftp, channel }),
        Err(error) => {
            goodbye(handle).await;
            Err(error)
        }
    }
}

impl Connection {
    /// Closes the SFTP session (its channel gets EOF and the server closes it, for which this waits at most `wait`) and
    /// then ends the connection with a disconnect.
    pub(super) async fn close(self, wait: Duration) {
        // Dropping the session ends its writer, which closes the channel's write half: the server gets EOF. (Its
        // `close()` would send the same EOF; the tests cannot tell the two apart.)
        drop(self.sftp);
        // The server answers the EOF by closing the channel. A client that leaves before lets that answer reach a closed
        // socket, and the reset it draws can end the server's session with an error instead of the disconnect.
        let _ = tokio::time::timeout(wait, self.channel).await;
        goodbye(self.handle).await;
    }
}

/// Sends the disconnect and waits until the session has sent it and ended, both within [`GOODBYE_WAIT`].
async fn goodbye(handle: Handle<KeyCheck>) {
    let _ = tokio::time::timeout(GOODBYE_WAIT, async {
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

/// Opens the SFTP channel and session, each SFTP call limited to `timeout` in whole seconds (at least one). The task
/// reads the channel ([`read_channel`]).
async fn open_sftp(handle: &Handle<KeyCheck>, timeout: Duration) -> Result<(SftpSession, JoinHandle<()>), UploadError> {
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
    // Not `Channel::into_stream`: dropping that stream closes the channel from this side at once, and russh then ignores
    // the server's close, which the end of the connection waits for.
    let (from_server, to_server) = channel.split();
    let (reader, bytes) = tokio::io::duplex(READ_BUFFER);
    let channel = tokio::spawn(read_channel(from_server, bytes));
    let stream = tokio::io::join(reader, to_server.make_writer());
    let sftp = within(timeout, SftpSession::new_with_config(stream, config))
        .await?
        .map_err(|error| opening_error(&sftp_error(&error, handle.is_closed())))?;
    Ok((sftp, channel))
}

/// Hands the channel's data on to `bytes` until the server closes the channel or the SSH session ends; the server's EOF
/// ends `bytes` too.
async fn read_channel(mut channel: ChannelReadHalf, mut bytes: DuplexStream) {
    // An error means that the SFTP session is gone: what still comes is dropped, but the close is still awaited.
    // After the close, and when the session ends, `wait` gives `None`.
    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { data } => {
                let _ = bytes.write_all(&data).await;
            }
            ChannelMsg::Eof => {
                let _ = bytes.shutdown().await;
            }
            _ => {}
        }
    }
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
