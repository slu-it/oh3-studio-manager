//! The connection test's check of the folder.

use rstest::rstest;

use super::tests::s;
use super::*;
use crate::fake::{Call, FakeRemote};
use crate::{RemoteError, RemoteErrorKind};

#[rstest]
#[case::in_a_folder("kalender", "kalender/.oh3-test.tmp", true)]
#[case::in_the_login_folder("", ".oh3-test.tmp", false)]
fn the_test_lists_the_folder_then_writes_and_removes_its_file(
    #[case] folder: &str,
    #[case] file: &str,
    #[case] checked: bool,
) {
    let mut fake = FakeRemote::new().dir("kalender");
    assert_eq!(test_folder(&mut fake, folder).unwrap(), TestOutcome::Writable);
    let mut expected = Vec::new();
    if checked {
        expected.push(Call::ExistsDir(s(folder)));
    }
    let listed = if folder.is_empty() { "." } else { folder };
    expected.extend([Call::List(s(listed)), Call::Write(s(file)), Call::Remove(s(file))]);
    assert_eq!(fake.calls(), expected);
    assert_eq!(fake.kind(file), None);
}

#[test]
fn the_test_of_a_missing_folder_says_so_and_makes_nothing() {
    let mut fake = FakeRemote::new();
    assert_eq!(
        test_folder(&mut fake, "/html/kalender").unwrap(),
        TestOutcome::FolderMissing
    );
    assert_eq!(fake.calls(), [Call::ExistsDir(s("/html/kalender"))]);
    assert_eq!(fake.kind("/html"), None);
}

#[test]
fn the_test_in_a_chrooted_login_folder_is_refused() {
    let mut fake = FakeRemote::chrooted();
    let error = test_folder(&mut fake, "").unwrap_err();
    assert!(
        matches!(&error, UploadError::Folder { path, source }
            if path == "." && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
    assert_eq!(fake.kind("/.oh3-test.tmp"), None);
}

#[rstest]
#[case::checking(0, RemoteErrorKind::PermissionDenied)]
#[case::removing(3, RemoteErrorKind::Failure)]
fn a_failed_test_step_is_a_folder_error(#[case] index: usize, #[case] kind: RemoteErrorKind) {
    let mut fake = FakeRemote::new().dir("kalender").fail_call(index, kind, "the detail");
    let error = test_folder(&mut fake, "kalender").unwrap_err();
    assert!(
        matches!(&error, UploadError::Folder { path, source }
            if path == "kalender" && *source == RemoteError::new(kind, "the detail")),
        "{error:?}"
    );
    assert_eq!(fake.calls().len(), index + 1);
}

#[test]
fn a_transport_timeout_in_the_test_is_a_timeout() {
    let mut fake = FakeRemote::new()
        .dir("kalender")
        .fail_call(1, RemoteErrorKind::Timeout, "the detail");
    let error = test_folder(&mut fake, "kalender").unwrap_err();
    assert!(matches!(error, UploadError::Timeout), "{error:?}");
}

#[test]
fn a_lost_connection_in_the_test_is_unreachable() {
    let mut fake = FakeRemote::new()
        .dir("kalender")
        .fail_call(1, RemoteErrorKind::Disconnected, "the detail");
    let error = test_folder(&mut fake, "kalender").unwrap_err();
    assert!(
        matches!(&error, UploadError::Unreachable { detail } if detail == "the detail"),
        "{error:?}"
    );
}

#[test]
fn a_symlink_with_the_name_of_the_test_file_is_not_written_through() {
    let mut fake = FakeRemote::new()
        .dir("kalender")
        .file("kalender/important", b"keep me")
        .symlink("kalender/.oh3-test.tmp", "important");
    let error = test_folder(&mut fake, "kalender").unwrap_err();
    assert!(
        matches!(&error, UploadError::File { name, source }
            if name == ".oh3-test.tmp" && source.detail == ".oh3-test.tmp is not a regular file"),
        "{error:?}"
    );
    assert_eq!(fake.bytes("kalender/important"), Some(&b"keep me"[..]));
    assert_eq!(fake.kind("kalender/.oh3-test.tmp"), Some(EntryKind::Symlink));
    assert!(
        !fake
            .calls()
            .iter()
            .any(|call| matches!(call, Call::Write(_) | Call::Remove(_)))
    );
}

#[test]
fn a_folder_with_the_name_of_the_test_file_is_refused() {
    let mut fake = FakeRemote::new().dir(".oh3-test.tmp");
    let error = test_folder(&mut fake, "").unwrap_err();
    assert!(
        matches!(&error, UploadError::File { name, .. } if name == ".oh3-test.tmp"),
        "{error:?}"
    );
    assert_eq!(fake.kind(".oh3-test.tmp"), Some(EntryKind::Dir));
}

#[test]
fn a_failed_listing_stops_the_test_before_anything_is_written() {
    let mut fake = FakeRemote::new()
        .dir("kalender")
        .fail_call(1, RemoteErrorKind::PermissionDenied, "no list");
    let error = test_folder(&mut fake, "kalender").unwrap_err();
    assert!(
        matches!(&error, UploadError::Folder { path, source }
            if path == "kalender" && *source == RemoteError::new(RemoteErrorKind::PermissionDenied, "no list")),
        "{error:?}"
    );
    assert_eq!(
        fake.calls(),
        [Call::ExistsDir(s("kalender")), Call::List(s("kalender"))]
    );
}
