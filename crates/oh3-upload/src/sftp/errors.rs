//! How the transport's failures become [`UploadError`]s and [`RemoteError`]s: by what the library reports (an I/O
//! error's kind, russh's error variant, the SFTP status), never by its text. Every `detail` is the library's text,
//! which never holds the password (russh sends it and forgets it).

use std::io;

use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::StatusCode;

use crate::{KeyCheck, RemoteError, RemoteErrorKind, UploadError};

/// A failed name lookup or TCP connect: the connect timeout is a [`UploadError::Timeout`], anything else (unknown
/// name, refused, unreachable, reset) leaves the server unreachable.
pub(super) fn tcp_error(error: &io::Error) -> UploadError {
    if error.kind() == io::ErrorKind::TimedOut {
        UploadError::Timeout
    } else {
        UploadError::Unreachable {
            detail: error.to_string(),
        }
    }
}

/// A failed SSH step: the handshake, the login or opening the SFTP channel.
pub(super) fn ssh_error(error: &russh::Error) -> UploadError {
    use russh::Error;
    match error {
        Error::IO(error) => tcp_error(error),
        Error::Disconnect | Error::HUP | Error::SendError | Error::RecvError => UploadError::Unreachable {
            detail: error.to_string(),
        },
        Error::ConnectionTimeout | Error::KeepaliveTimeout | Error::InactivityTimeout | Error::Elapsed(_) => {
            UploadError::Timeout
        }
        _ => UploadError::Other {
            detail: error.to_string(),
        },
    }
}

/// A failed SFTP call; `closed` tells whether the SSH connection has ended, which the SFTP client reports only as a
/// closed session.
pub(super) fn sftp_error(error: &SftpError, closed: bool) -> RemoteError {
    let kind = match error {
        SftpError::Status(status) => match status.status_code {
            StatusCode::NoSuchFile => RemoteErrorKind::NoSuchFile,
            StatusCode::PermissionDenied => RemoteErrorKind::PermissionDenied,
            StatusCode::Failure => RemoteErrorKind::Failure,
            StatusCode::NoConnection | StatusCode::ConnectionLost => RemoteErrorKind::Disconnected,
            _ => RemoteErrorKind::Other,
        },
        SftpError::Timeout => RemoteErrorKind::Timeout,
        _ if closed => RemoteErrorKind::Disconnected,
        _ => RemoteErrorKind::Other,
    };
    RemoteError::new(kind, error.to_string())
}

/// A failed step while opening the SFTP session: its timeout and a lost connection keep their meaning.
pub(super) fn opening_error(error: &RemoteError) -> UploadError {
    match error.kind {
        RemoteErrorKind::Timeout => UploadError::Timeout,
        RemoteErrorKind::Disconnected => UploadError::Unreachable {
            detail: error.to_string(),
        },
        _ => UploadError::Other {
            detail: error.to_string(),
        },
    }
}

/// The host-key check's verdict: only a trusted key goes on to the login.
pub(super) fn key_verdict(check: KeyCheck) -> Result<(), UploadError> {
    match check {
        KeyCheck::Trusted => Ok(()),
        KeyCheck::Unknown(offered) => Err(UploadError::KeyUnknown(Box::new(offered))),
        KeyCheck::Changed { trusted, offered } => Err(UploadError::KeyChanged {
            trusted: Box::new(trusted),
            offered: Box::new(offered),
        }),
    }
}

#[cfg(test)]
mod tests;
