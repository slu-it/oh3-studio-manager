use rstest::rstest;

use super::*;

fn key(algorithm: &str, base64: &str) -> HostKey {
    HostKey {
        algorithm: algorithm.to_string(),
        base64: base64.to_string(),
        fingerprint: format!("SHA256:{base64}-print"),
    }
}

#[test]
fn the_same_key_is_trusted() {
    let trusted = key("ssh-ed25519", "AAAAC3Nza");
    assert_eq!(check_key(Some(&trusted), &trusted.clone()), KeyCheck::Trusted);
}

#[test]
fn the_same_key_with_another_fingerprint_text_is_trusted() {
    let trusted = key("ssh-ed25519", "AAAAC3Nza");
    let offered = HostKey {
        fingerprint: "SHA256:other".to_string(),
        ..trusted.clone()
    };
    assert_eq!(check_key(Some(&trusted), &offered), KeyCheck::Trusted);
}

#[test]
fn a_key_without_a_trusted_one_is_unknown() {
    let offered = key("ssh-ed25519", "AAAAC3Nza");
    assert_eq!(check_key(None, &offered), KeyCheck::Unknown(offered.clone()));
}

#[rstest]
#[case::another_key("ssh-ed25519", "AAAAC3Nzb")]
#[case::another_algorithm_with_the_same_base64("ssh-rsa", "AAAAC3Nza")]
fn a_different_key_is_changed(#[case] algorithm: &str, #[case] base64: &str) {
    let trusted = key("ssh-ed25519", "AAAAC3Nza");
    let offered = key(algorithm, base64);
    assert_eq!(
        check_key(Some(&trusted), &offered),
        KeyCheck::Changed {
            trusted: trusted.clone(),
            offered: offered.clone()
        }
    );
}

#[test]
fn a_password_shows_as_stars_in_debug_and_display() {
    let password = Password::new("s3cr3t-pw".to_string());
    assert_eq!(format!("{password:?}"), "***");
    assert_eq!(format!("{password}"), "***");
    assert_eq!(password.expose(), "s3cr3t-pw");
}

/// The key in the form the error's field holds it.
fn as_field<T: From<HostKey>>(key: HostKey) -> T {
    T::from(key)
}

fn remote_error() -> RemoteError {
    RemoteError::new(RemoteErrorKind::PermissionDenied, "Permission denied")
}

/// One error of each kind.
fn every_error() -> Vec<UploadError> {
    vec![
        UploadError::Unreachable {
            detail: "Connection refused (os error 111)".to_string(),
        },
        UploadError::Timeout,
        UploadError::LoginRefused,
        UploadError::KeyUnknown(Box::new(key("ssh-ed25519", "AAAAC3Nza"))),
        UploadError::KeyChanged {
            trusted: Box::new(key("ssh-ed25519", "AAAAC3Nza")),
            offered: Box::new(key("ssh-ed25519", "AAAAC3Nzb")),
        },
        UploadError::Folder {
            path: "kalender".to_string(),
            source: remote_error(),
        },
        UploadError::File {
            name: "studios.json".to_string(),
            source: remote_error(),
        },
        UploadError::Local {
            path: PathBuf::from("website/studios.json"),
            source: std::io::Error::other("unreadable"),
        },
        UploadError::Other {
            detail: "channel closed".to_string(),
        },
    ]
}

#[test]
fn neither_a_target_nor_an_error_shows_the_password() {
    let secret = "s3cr3t-pw";
    let target = Target {
        host: "sftp.example.org".to_string(),
        port: 22,
        user: "oh3".to_string(),
        folder: "kalender".to_string(),
    };
    let shown = format!("{target:?}");
    assert!(
        shown.contains("sftp.example.org") && shown.contains("kalender"),
        "{shown}"
    );
    for error in every_error() {
        let shown = format!("{target:?} {error} {error:?}");
        assert!(!shown.contains(secret), "{shown}");
    }
}

#[rstest]
#[case::unreachable(UploadError::Unreachable { detail: "refused".to_string() }, true)]
#[case::timeout(UploadError::Timeout, true)]
#[case::login_refused(UploadError::LoginRefused, false)]
#[case::key_unknown(UploadError::KeyUnknown(as_field(key("ssh-ed25519", "AAAAC3Nza"))), false)]
#[case::key_changed(UploadError::KeyChanged {
    trusted: as_field(key("ssh-ed25519", "AAAAC3Nza")),
    offered: as_field(key("ssh-ed25519", "AAAAC3Nzb")),
}, false)]
#[case::folder(UploadError::Folder { path: "kalender".to_string(), source: remote_error() }, true)]
#[case::file(UploadError::File { name: "studios.json".to_string(), source: remote_error() }, true)]
#[case::local(UploadError::Local { path: PathBuf::from("website"), source: std::io::Error::other("unreadable") }, true)]
#[case::other(UploadError::Other { detail: "channel closed".to_string() }, true)]
fn only_a_refused_login_or_a_key_problem_is_not_retried(#[case] error: UploadError, #[case] expected: bool) {
    assert_eq!(error.retries(), expected, "{error:?}");
}

#[test]
fn a_new_map_is_empty_and_clear_empties_it() {
    let mut map = UploadMap::new();
    assert!(map.is_empty());
    map.0.insert("studios.json".to_string(), b"{}".to_vec());
    assert!(!map.is_empty());
    map.clear();
    assert!(map.is_empty());
}

#[test]
fn the_maps_debug_shows_names_and_lengths_not_the_bytes() {
    let mut map = UploadMap::new();
    map.0.insert("studios.json".to_string(), b"{\"secret\"}".to_vec());
    assert_eq!(format!("{map:?}"), "{\"studios.json\": 10}");
}

#[test]
fn a_remote_error_shows_its_kind_and_detail() {
    assert_eq!(remote_error().to_string(), "permission denied: Permission denied");
}
