//! The SFTP transport against an in-process server (`common`): the host-key check before the password, the login, the
//! mirror over a real SFTP session, the timeouts and the clean close. Loopback only; no sshd.

// A test file: a failed unwrap is the failure.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, Instant};

use rstest::rstest;
use tempfile::TempDir;

use common::TestServer;
use oh3_upload::{
    HostKey, Password, RemoteError, RemoteErrorKind, Report, Target, TestOutcome, Transport, UploadError, UploadMap,
    test_connection, upload,
};

const USER: &str = "oh3";
/// A password no library text contains by chance: no error may show it.
const PASSWORD: &str = "hunter2-secret";
const A: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-00000000000a";
const GONE: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-0000000000ff";
/// Another ed25519 key than any server's (made with `ssh-keygen -t ed25519`).
const OTHER_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";

fn target(server: &TestServer, folder: &str) -> Target {
    Target {
        host: "127.0.0.1".to_string(),
        port: server.port,
        user: USER.to_string(),
        folder: folder.to_string(),
    }
}

fn password() -> Password {
    Password::new(PASSWORD.to_string())
}

fn trusted(server: &TestServer) -> HostKey {
    HostKey::parse(&server.key_line()).unwrap()
}

/// The generated files of studio A and the combined calendar, each larger than one SFTP write packet (32 KiB) and
/// with bytes of its own.
fn local_files() -> (TempDir, BTreeMap<String, Vec<u8>>) {
    let dir = tempfile::tempdir().unwrap();
    let mut files = BTreeMap::new();
    let names = [A, "studios"]
        .iter()
        .flat_map(|stem| ["html", "json", "ics"].map(|extension| format!("{stem}.{extension}")));
    for (index, name) in names.enumerate() {
        let step = u8::try_from(index + 3).unwrap();
        let bytes: Vec<u8> = (0..40_000_u32)
            .map(|byte| step.wrapping_mul(byte.to_le_bytes()[0]))
            .collect();
        fs::write(dir.path().join(&name), &bytes).unwrap();
        files.insert(name, bytes);
    }
    (dir, files)
}

/// `files` by their remote path in `folder`.
fn in_folder(folder: &str, files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .map(|(name, bytes)| (format!("{folder}/{name}"), bytes.clone()))
        .collect()
}

fn far_deadline() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// Neither text of `error` shows the password.
fn assert_no_password(error: &UploadError) {
    let shown = format!("{error} {error:?}");
    assert!(!shown.contains(PASSWORD), "{shown}");
}

fn upload_to(server: &TestServer, folder: &str, key: Option<&HostKey>) -> Result<Report, UploadError> {
    let (local, _) = local_files();
    upload(
        &target(server, folder),
        &password(),
        key,
        local.path(),
        &mut UploadMap::new(),
        far_deadline(),
        &Instant::now,
    )
}

#[test]
fn an_upload_with_the_trusted_key_puts_the_files_into_the_folder_and_a_second_uploads_none() {
    let server = TestServer::start(USER, PASSWORD);
    let (local, files) = local_files();
    let target = target(&server, "kalender");
    let key = trusted(&server);
    let mut map = UploadMap::new();
    let first = upload(
        &target,
        &password(),
        Some(&key),
        local.path(),
        &mut map,
        far_deadline(),
        &Instant::now,
    );
    assert_eq!(
        first.unwrap(),
        Report {
            uploaded: 6,
            removed: 0
        }
    );
    assert_eq!(server.files(), in_folder("/kalender", &files));
    assert_eq!(server.renames(), (6, 0));

    server.file(&format!("/kalender/{GONE}.json"), b"{}");
    let second = upload(
        &target,
        &password(),
        Some(&key),
        local.path(),
        &mut map,
        far_deadline(),
        &Instant::now,
    );
    assert_eq!(
        second.unwrap(),
        Report {
            uploaded: 0,
            removed: 1
        }
    );
    assert_eq!(server.files(), in_folder("/kalender", &files));
}

#[test]
fn without_posix_rename_an_upload_replaces_a_file_by_removing_it_and_renaming() {
    let server = TestServer::start(USER, PASSWORD);
    server.without_posix_rename();
    server.dir("/kalender");
    server.file("/kalender/studios.json", b"old");
    let (local, files) = local_files();
    let report = upload(
        &target(&server, "kalender"),
        &password(),
        Some(&trusted(&server)),
        local.path(),
        &mut UploadMap::new(),
        far_deadline(),
        &Instant::now,
    );
    assert_eq!(
        report.unwrap(),
        Report {
            uploaded: 6,
            removed: 0
        }
    );
    assert_eq!(server.files(), in_folder("/kalender", &files));
    assert_eq!(server.renames(), (0, 6));
}

#[test]
fn a_folder_with_the_name_of_a_file_stops_the_upload_before_that_file_is_written() {
    let server = TestServer::start(USER, PASSWORD);
    server.dir("/kalender");
    server.dir(&format!("/kalender/{A}.html"));
    let error = upload_to(&server, "kalender", Some(&trusted(&server))).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::File {
                name: format!("{A}.html"),
                source: RemoteError::new(RemoteErrorKind::Failure, format!("{A}.html is not a regular file")),
            }
        )
    );
    let written: Vec<String> = server.files().into_keys().collect();
    assert!(
        !written.iter().any(|path| path.contains(&format!("{A}.html"))),
        "{written:?}"
    );
}

#[test]
fn an_upload_into_a_folder_that_is_a_symlink_puts_the_files_where_it_points() {
    let server = TestServer::start(USER, PASSWORD);
    server.dir("/html");
    server.symlink("/kalender", "html");
    let (local, files) = local_files();
    let report = upload(
        &target(&server, "kalender"),
        &password(),
        Some(&trusted(&server)),
        local.path(),
        &mut UploadMap::new(),
        far_deadline(),
        &Instant::now,
    );
    assert_eq!(
        report.unwrap(),
        Report {
            uploaded: 6,
            removed: 0
        }
    );
    assert_eq!(server.files(), in_folder("/html", &files));
}

#[test]
fn a_symlink_named_like_a_file_stops_the_upload_before_anything_is_written() {
    let server = TestServer::start(USER, PASSWORD);
    server.dir("/kalender");
    server.dir("/elsewhere");
    // The first file to go up (the JSON files go first, by name).
    server.symlink(&format!("/kalender/{A}.json"), "/elsewhere/target.json");
    let error = upload_to(&server, "kalender", Some(&trusted(&server))).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::File {
                name: format!("{A}.json"),
                source: RemoteError::new(RemoteErrorKind::Failure, format!("{A}.json is not a regular file")),
            }
        )
    );
    assert_eq!(server.files(), BTreeMap::new());
}

#[test]
fn an_upload_past_its_deadline_stops_with_a_timeout_and_writes_nothing() {
    let server = TestServer::start(USER, PASSWORD);
    let (local, _) = local_files();
    let start = Instant::now();
    let result = upload(
        &target(&server, ""),
        &password(),
        Some(&trusted(&server)),
        local.path(),
        &mut UploadMap::new(),
        start,
        &|| start,
    );
    assert!(matches!(result, Err(UploadError::Timeout)), "{result:?}");
    assert_eq!(server.files(), BTreeMap::new());
}

#[test]
fn an_unknown_key_stops_before_any_password_is_sent() {
    let server = TestServer::start(USER, PASSWORD);
    let error = upload_to(&server, "", None).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!("{:?}", UploadError::KeyUnknown(Box::new(trusted(&server))))
    );
    assert_eq!(server.password_attempts(), 0);
    assert_eq!(server.files(), BTreeMap::new());
    assert_no_password(&error);
}

#[test]
fn a_changed_key_stops_before_any_password_is_sent() {
    let server = TestServer::start(USER, PASSWORD);
    let old = HostKey::parse(OTHER_KEY).unwrap();
    let error = test_connection(&target(&server, ""), &password(), Some(&old)).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::KeyChanged {
                trusted: Box::new(old),
                offered: Box::new(trusted(&server)),
            }
        )
    );
    assert_eq!(server.password_attempts(), 0);
    assert_no_password(&error);
}

#[test]
fn a_wrong_password_is_a_refused_login() {
    let server = TestServer::start(USER, "another-password");
    let error = upload_to(&server, "", Some(&trusted(&server))).unwrap_err();
    assert!(matches!(error, UploadError::LoginRefused), "{error:?}");
    assert_eq!(server.password_attempts(), 1);
    assert_eq!(server.files(), BTreeMap::new());
    assert_no_password(&error);
}

#[test]
fn a_refused_port_is_unreachable_at_once() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let target = Target {
        host: "127.0.0.1".to_string(),
        port,
        user: USER.to_string(),
        folder: String::new(),
    };
    let start = Instant::now();
    let error = test_connection(&target, &password(), None).unwrap_err();
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    assert!(matches!(error, UploadError::Unreachable { .. }), "{error:?}");
    assert_no_password(&error);
}

#[test]
fn a_server_that_stalls_past_the_call_timeout_gives_a_timeout() {
    let server = TestServer::start(USER, PASSWORD);
    server.stall(Duration::from_secs(30));
    let (local, _) = local_files();
    let key = trusted(&server);
    let target = target(&server, "kalender");
    let password = password();
    let transport = Transport::new(&target, &password, Some(&key)).with_timeout(Duration::from_secs(1));
    let start = Instant::now();
    let error = transport
        .upload(local.path(), &mut UploadMap::new(), far_deadline(), &Instant::now)
        .unwrap_err();
    assert!(matches!(error, UploadError::Timeout), "{error:?}");
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
    assert_no_password(&error);
}

#[derive(Debug, Clone, Copy)]
enum Folder {
    Existing,
    Missing,
    AFile,
    SymlinkToADir,
}

#[rstest]
#[case::writable(Folder::Existing, TestOutcome::Writable)]
#[case::missing(Folder::Missing, TestOutcome::FolderMissing)]
#[case::a_file_is_no_folder(Folder::AFile, TestOutcome::FolderMissing)]
#[case::a_symlink_to_a_folder_is_one(Folder::SymlinkToADir, TestOutcome::Writable)]
fn the_connection_test_checks_the_folder_and_leaves_nothing_behind(
    #[case] folder: Folder,
    #[case] expected: TestOutcome,
) {
    let server = TestServer::start(USER, PASSWORD);
    match folder {
        Folder::Existing => server.dir("/kalender"),
        Folder::Missing => {}
        Folder::AFile => server.file("/kalender", b"a file"),
        Folder::SymlinkToADir => {
            server.dir("/html");
            server.symlink("/kalender", "html");
        }
    }
    let before = server.files();
    let outcome = test_connection(&target(&server, "kalender"), &password(), Some(&trusted(&server)));
    assert_eq!(outcome.unwrap(), expected);
    assert_eq!(server.files(), before);
}

#[test]
fn the_connection_test_reports_a_read_only_login_folder_as_permission_denied() {
    let server = TestServer::start(USER, PASSWORD);
    server.read_only("/");
    let error = test_connection(&target(&server, ""), &password(), Some(&trusted(&server))).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::Folder {
                path: ".".to_string(),
                source: RemoteError::new(
                    RemoteErrorKind::PermissionDenied,
                    "Permission denied: Permission denied"
                ),
            }
        )
    );
    assert_no_password(&error);
}

#[test]
fn the_connection_test_reports_a_folder_it_may_not_look_into_as_permission_denied() {
    let server = TestServer::start(USER, PASSWORD);
    server.dir("/locked");
    server.locked("/locked");
    let error = test_connection(
        &target(&server, "locked/kalender"),
        &password(),
        Some(&trusted(&server)),
    )
    .unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::Folder {
                path: "locked/kalender".to_string(),
                source: RemoteError::new(
                    RemoteErrorKind::PermissionDenied,
                    "Permission denied: Permission denied"
                ),
            }
        )
    );
}

#[test]
fn a_server_that_refuses_sftp_says_so_at_once() {
    let server = TestServer::start(USER, PASSWORD);
    server.refuse_sftp();
    let start = Instant::now();
    let error = test_connection(&target(&server, ""), &password(), Some(&trusted(&server))).unwrap_err();
    assert_eq!(
        format!("{error:?}"),
        format!(
            "{:?}",
            UploadError::Other {
                detail: "the server refused SFTP".to_string()
            }
        )
    );
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}

#[derive(Debug, Clone, Copy)]
enum Ending {
    Uploaded,
    FolderRefused,
    PasswordRefused,
    LoginTimedOut,
    SftpRefused,
}

#[rstest]
#[case::after_an_upload(Ending::Uploaded, 1)]
#[case::after_a_refused_folder(Ending::FolderRefused, 1)]
#[case::after_a_login_timeout(Ending::LoginTimedOut, 0)]
#[case::after_a_refused_sftp_session(Ending::SftpRefused, 0)]
#[case::after_a_refused_password(Ending::PasswordRefused, 0)]
fn a_connection_ends_with_the_sftp_channel_closed_and_a_disconnect(
    #[case] ending: Ending,
    #[case] sftp_channels: usize,
) {
    let server = TestServer::start(USER, PASSWORD);
    let key = trusted(&server);
    let target = target(&server, "");
    let result = match ending {
        Ending::Uploaded => upload_to(&server, "", Some(&key)).map(|_| ()),
        Ending::FolderRefused => {
            server.read_only("/");
            test_connection(&target, &password(), Some(&key)).map(|_| ())
        }
        Ending::PasswordRefused => {
            test_connection(&target, &Password::new("wrong".to_string()), Some(&key)).map(|_| ())
        }
        Ending::LoginTimedOut => {
            // The server reads the disconnect once its answer is out, after the client gave up.
            server.stall_login(Duration::from_secs(2));
            let password = password();
            Transport::new(&target, &password, Some(&key))
                .with_timeout(Duration::from_secs(1))
                .test_connection()
                .map(|_| ())
        }
        Ending::SftpRefused => {
            server.refuse_sftp();
            test_connection(&target, &password(), Some(&key)).map(|_| ())
        }
    };
    assert_eq!(result.is_ok(), matches!(ending, Ending::Uploaded), "{result:?}");
    assert_eq!(server.ended_sessions(1), vec![Ok(())]);
    assert_eq!(server.eofs(), sftp_channels);
}

#[test]
fn the_client_leaves_only_after_the_server_closed_the_sftp_channel() {
    let server = TestServer::start(USER, PASSWORD);
    let key = trusted(&server);
    // Later than the default wait of 2 s.
    server.stall_close(Duration::from_secs(3));
    let target = target(&server, "");
    let password = password();
    let start = Instant::now();
    Transport::new(&target, &password, Some(&key))
        .with_close_wait(Duration::from_secs(60))
        .test_connection()
        .unwrap();
    assert_eq!(server.closes(), 1);
    // The server's close ended the wait, not its limit nor the session's 30 s of silence.
    assert!(start.elapsed() < Duration::from_secs(15), "{:?}", start.elapsed());
}

#[test]
fn a_server_that_does_not_close_the_sftp_channel_holds_the_client_for_the_close_wait_only() {
    let server = TestServer::start(USER, PASSWORD);
    let key = trusted(&server);
    server.stall_close(Duration::from_secs(20));
    let target = target(&server, "");
    let password = password();
    let start = Instant::now();
    Transport::new(&target, &password, Some(&key))
        .with_close_wait(Duration::from_millis(100))
        .test_connection()
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
    assert_eq!(server.closes(), 0);
}

#[test]
fn a_server_that_ends_the_sftp_output_but_keeps_the_channel_open_fails_the_test_at_once() {
    let server = TestServer::start(USER, PASSWORD);
    let key = trusted(&server);
    server.end_sftp_at_once();
    let target = target(&server, "");
    let password = password();
    let start = Instant::now();
    let error = Transport::new(&target, &password, Some(&key))
        .with_timeout(Duration::from_secs(20))
        .test_connection()
        .unwrap_err();
    assert!(matches!(error, UploadError::Other { .. }), "{error:?}");
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}

#[test]
fn the_servers_key_line_parses_to_the_fingerprint_of_its_key_and_back() {
    let server = TestServer::start(USER, PASSWORD);
    let key = HostKey::parse(&server.key_line()).unwrap();
    assert_eq!(key.fingerprint, server.fingerprint());
    assert_eq!(key.algorithm, "ssh-ed25519");
    assert_eq!(key.to_line(), server.key_line());
}
