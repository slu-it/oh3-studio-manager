use std::io;
use std::time::Duration;

use rstest::rstest;
use russh_sftp::protocol::{Status, StatusCode};

use super::*;
use crate::HostKey;

fn unreachable(detail: &str) -> UploadError {
    UploadError::Unreachable {
        detail: detail.to_string(),
    }
}

fn other(detail: &str) -> UploadError {
    UploadError::Other {
        detail: detail.to_string(),
    }
}

/// `UploadError` holds an `io::Error` in one variant and so has no `PartialEq`: compared by its `Debug`.
fn assert_same(actual: &UploadError, expected: &UploadError) {
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

// The texts are those the spike measured (spike-sftp/out/net.txt, net-drop.txt, penalty.txt).
#[rstest]
#[case::refused(io::Error::from(io::ErrorKind::ConnectionRefused), unreachable("connection refused"))]
#[case::reset(io::Error::from(io::ErrorKind::ConnectionReset), unreachable("connection reset"))]
#[case::unknown_name(
    io::Error::other("failed to lookup address information: No address associated with hostname"),
    unreachable("failed to lookup address information: No address associated with hostname")
)]
#[case::host_unreachable(io::Error::from(io::ErrorKind::HostUnreachable), unreachable("host unreachable"))]
#[case::connect_timeout(
    io::Error::new(io::ErrorKind::TimedOut, "connection timed out"),
    UploadError::Timeout
)]
fn a_failed_connect_is_unreachable_or_a_timeout(#[case] error: io::Error, #[case] expected: UploadError) {
    assert_same(&tcp_error(&error), &expected);
}

/// The error a `tokio::time::timeout` gives (its constructor is private).
fn elapsed() -> tokio::time::error::Elapsed {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async { tokio::time::timeout(Duration::ZERO, std::future::pending::<()>()).await })
        .unwrap_err()
}

#[rstest]
#[case::reset_during_the_handshake(
    russh::Error::IO(io::Error::from(io::ErrorKind::ConnectionReset)),
    unreachable("connection reset")
)]
#[case::io_timeout(russh::Error::IO(io::Error::from(io::ErrorKind::TimedOut)), UploadError::Timeout)]
#[case::disconnect(russh::Error::Disconnect, unreachable("Disconnected"))]
#[case::closed_by_the_server(russh::Error::HUP, unreachable("Connection closed by the remote side"))]
#[case::session_gone_on_send(russh::Error::SendError, unreachable("Channel send error"))]
#[case::session_gone_on_receive(
    russh::Error::RecvError,
    unreachable("Unable to receive more messages from the channel")
)]
#[case::connection_timeout(russh::Error::ConnectionTimeout, UploadError::Timeout)]
#[case::keepalive_timeout(russh::Error::KeepaliveTimeout, UploadError::Timeout)]
#[case::inactivity_timeout(russh::Error::InactivityTimeout, UploadError::Timeout)]
#[case::elapsed(russh::Error::Elapsed(elapsed()), UploadError::Timeout)]
#[case::refused_key(russh::Error::UnknownKey, other("Unknown server key"))]
#[case::kex_failed(russh::Error::Kex, other("Key exchange failed"))]
#[case::channel_refused(
    russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::AdministrativelyProhibited),
    other("Failed to open channel (AdministrativelyProhibited)")
)]
fn a_failed_ssh_step_maps_by_its_variant(#[case] error: russh::Error, #[case] expected: UploadError) {
    assert_same(&ssh_error(&error), &expected);
}

fn status(code: StatusCode, message: &str) -> SftpError {
    SftpError::Status(Status {
        id: 7,
        status_code: code,
        error_message: message.to_string(),
        language_tag: String::new(),
    })
}

// The texts are OpenSSH's (spike-sftp/out/sftp-ops.txt).
#[rstest]
#[case::no_such_file(
    status(StatusCode::NoSuchFile, "No such file"),
    RemoteErrorKind::NoSuchFile,
    "No such file: No such file"
)]
#[case::permission_denied(
    status(StatusCode::PermissionDenied, "Permission denied"),
    RemoteErrorKind::PermissionDenied,
    "Permission denied: Permission denied"
)]
#[case::failure(status(StatusCode::Failure, "Failure"), RemoteErrorKind::Failure, "Failure: Failure")]
#[case::no_connection(
    status(StatusCode::NoConnection, "x"),
    RemoteErrorKind::Disconnected,
    "No connection: x"
)]
#[case::connection_lost(
    status(StatusCode::ConnectionLost, "x"),
    RemoteErrorKind::Disconnected,
    "Connection lost: x"
)]
#[case::unsupported(
    status(StatusCode::OpUnsupported, "x"),
    RemoteErrorKind::Other,
    "Operation unsupported: x"
)]
#[case::bad_message(status(StatusCode::BadMessage, "x"), RemoteErrorKind::Other, "Bad message: x")]
#[case::eof(status(StatusCode::Eof, "x"), RemoteErrorKind::Other, "Eof: x")]
#[case::timeout(SftpError::Timeout, RemoteErrorKind::Timeout, "Timeout")]
#[case::io(SftpError::IO("broken pipe".to_string()), RemoteErrorKind::Other, "I/O: broken pipe")]
#[case::unexpected(SftpError::UnexpectedPacket, RemoteErrorKind::Other, "Unexpected packet")]
#[case::closed_session(
    SftpError::UnexpectedBehavior("session closed".to_string()),
    RemoteErrorKind::Other,
    "session closed"
)]
fn a_failed_sftp_call_on_a_live_connection_maps_by_its_status(
    #[case] error: SftpError,
    #[case] kind: RemoteErrorKind,
    #[case] detail: &str,
) {
    assert_eq!(sftp_error(&error, false), RemoteError::new(kind, detail));
}

#[rstest]
#[case::closed_session(
    SftpError::UnexpectedBehavior("session closed".to_string()),
    RemoteErrorKind::Disconnected,
    "session closed"
)]
#[case::io(SftpError::IO("broken pipe".to_string()), RemoteErrorKind::Disconnected, "I/O: broken pipe")]
#[case::status_keeps_its_kind(
    status(StatusCode::PermissionDenied, "Permission denied"),
    RemoteErrorKind::PermissionDenied,
    "Permission denied: Permission denied"
)]
#[case::timeout_keeps_its_kind(SftpError::Timeout, RemoteErrorKind::Timeout, "Timeout")]
fn a_failed_sftp_call_after_the_connection_ended_is_disconnected_unless_the_server_said_why(
    #[case] error: SftpError,
    #[case] kind: RemoteErrorKind,
    #[case] detail: &str,
) {
    assert_eq!(sftp_error(&error, true), RemoteError::new(kind, detail));
}

#[rstest]
#[case::timeout(RemoteErrorKind::Timeout, UploadError::Timeout)]
#[case::disconnected(RemoteErrorKind::Disconnected, unreachable("disconnected: session closed"))]
#[case::refused(RemoteErrorKind::PermissionDenied, other("permission denied: session closed"))]
#[case::other(RemoteErrorKind::Other, other("error: session closed"))]
fn a_failed_sftp_opening_keeps_a_timeout_and_a_lost_connection(
    #[case] kind: RemoteErrorKind,
    #[case] expected: UploadError,
) {
    assert_same(&opening_error(&RemoteError::new(kind, "session closed")), &expected);
}

fn host_key(base64: &str) -> HostKey {
    HostKey {
        algorithm: "ssh-ed25519".to_string(),
        base64: base64.to_string(),
        fingerprint: format!("SHA256:{base64}"),
    }
}

#[test]
fn only_a_trusted_key_goes_on() {
    assert_same(
        &key_verdict(KeyCheck::Trusted).map_or_else(|error| error, |()| other("went on")),
        &other("went on"),
    );
}

#[test]
fn an_unknown_key_stops_with_the_offered_key() {
    let verdict = key_verdict(KeyCheck::Unknown(host_key("AAAA")));
    assert_same(
        &verdict.err().unwrap_or_else(|| other("went on")),
        &UploadError::KeyUnknown(Box::new(host_key("AAAA"))),
    );
}

#[test]
fn a_changed_key_stops_with_both_keys() {
    let verdict = key_verdict(KeyCheck::Changed {
        trusted: host_key("AAAA"),
        offered: host_key("BBBB"),
    });
    assert_same(
        &verdict.err().unwrap_or_else(|| other("went on")),
        &UploadError::KeyChanged {
            trusted: Box::new(host_key("AAAA")),
            offered: Box::new(host_key("BBBB")),
        },
    );
}
