//! The runs that stop at an error: which error, which calls were made, what the map holds.

use std::collections::BTreeSet;

use rstest::rstest;

use super::tests::{held, local_dir, local_names, mirror, s};
use super::*;
use crate::fake::{Call, FakeRemote};
use crate::{RemoteError, RemoteErrorKind};

const A: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-00000000000a";
const GONE: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-0000000000ff";

#[test]
fn without_posix_rename_a_refused_remove_of_the_old_file_stops_the_run() {
    let dir = local_dir(&[s("studios.json"), s("studios.ics")]);
    let mut fake = FakeRemote::new()
        .without_posix_rename()
        .file("studios.json", b"old")
        // List, write, posix_rename, then the remove.
        .fail_call(3, RemoteErrorKind::PermissionDenied, "Permission denied");
    let mut map = UploadMap::new();
    let error = mirror(&mut fake, "", dir.path(), &mut map).unwrap_err();
    assert!(
        matches!(&error, UploadError::File { name, source } if name == "studios.json"
            && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
    assert_eq!(fake.calls().last(), Some(&Call::Remove(s("studios.json"))));
    assert!(map.is_empty());
}

/// Runs the six local files into the existing `kalender` with the call `failing` refused with `kind`; gives the error,
/// the calls made and the map.
fn fail_at(failing: &Call, kind: RemoteErrorKind) -> (UploadError, Vec<Call>, UploadMap) {
    let dir = local_dir(&local_names());
    let fake = FakeRemote::new()
        .dir("kalender")
        .file(&format!("kalender/{GONE}.json"), b"old");
    // The failing call's index in a run that succeeds.
    let mut probe = fake.clone();
    mirror(&mut probe, "kalender", dir.path(), &mut UploadMap::new()).unwrap();
    let index = probe.calls().iter().position(|call| call == failing).unwrap();
    let mut fake = fake.fail_call(index, kind, "the detail");
    let mut map = UploadMap::new();
    let error = mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap_err();
    (error, fake.calls().to_vec(), map)
}

#[test]
fn a_failure_in_the_middle_stops_the_run_and_the_map_keeps_what_went_up() {
    let failing = Call::Write(format!("kalender/.{A}.ics.tmp"));
    let (error, calls, map) = fail_at(&failing, RemoteErrorKind::Failure);
    let expected_name = format!("{A}.ics");
    assert!(
        matches!(&error, UploadError::File { name, source }
            if *name == expected_name && *source == RemoteError::new(RemoteErrorKind::Failure, "the detail")),
        "{error:?}"
    );
    assert_eq!(calls.last(), Some(&failing));
    assert_eq!(held(&map), BTreeSet::from([format!("{A}.json"), s("studios.json")]));
}

#[test]
fn a_refused_rename_names_the_file_and_keeps_it_out_of_the_map() {
    let failing = Call::PosixRename(s("kalender/.studios.json.tmp"), s("kalender/studios.json"));
    let (error, calls, map) = fail_at(&failing, RemoteErrorKind::Failure);
    assert!(
        matches!(&error, UploadError::File { name, .. } if name == "studios.json"),
        "{error:?}"
    );
    assert_eq!(calls.last(), Some(&failing));
    assert_eq!(held(&map), BTreeSet::from([format!("{A}.json")]));
}

#[test]
fn a_refused_removal_of_a_stale_file_names_it() {
    let failing = Call::Remove(format!("kalender/{GONE}.json"));
    let (error, calls, map) = fail_at(&failing, RemoteErrorKind::PermissionDenied);
    let expected_name = format!("{GONE}.json");
    assert!(
        matches!(&error, UploadError::File { name, source }
            if *name == expected_name && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
    assert_eq!(calls.last(), Some(&failing));
    assert_eq!(held(&map), local_names().into_iter().collect());
}

#[rstest]
#[case::checking_it(Call::ExistsDir(s("kalender")))]
#[case::listing_it(Call::List(s("kalender")))]
fn a_failed_folder_step_names_the_folder_and_uploads_nothing(#[case] failing: Call) {
    let (error, calls, map) = fail_at(&failing, RemoteErrorKind::PermissionDenied);
    assert!(
        matches!(&error, UploadError::Folder { path, source }
            if path == "kalender" && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
    assert_eq!(calls.last(), Some(&failing));
    assert!(map.is_empty());
}

#[rstest]
#[case::in_a_folder_step(Call::List(s("kalender")))]
#[case::in_a_file_step(Call::Write(s("kalender/.studios.json.tmp")))]
fn a_transport_timeout_is_a_timeout(#[case] failing: Call) {
    let (error, calls, _) = fail_at(&failing, RemoteErrorKind::Timeout);
    assert!(matches!(error, UploadError::Timeout), "{error:?}");
    assert_eq!(calls.last(), Some(&failing));
}

#[rstest]
#[case::in_a_folder_step(Call::List(s("kalender")))]
#[case::in_a_file_step(Call::Write(s("kalender/.studios.json.tmp")))]
fn a_lost_connection_is_unreachable_with_its_detail(#[case] failing: Call) {
    let (error, _, _) = fail_at(&failing, RemoteErrorKind::Disconnected);
    assert!(
        matches!(&error, UploadError::Unreachable { detail } if detail == "the detail"),
        "{error:?}"
    );
}

#[test]
fn a_folder_that_cannot_be_made_in_a_read_only_login_folder_is_a_folder_error() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::chrooted();
    let error = mirror(&mut fake, "kalender", dir.path(), &mut UploadMap::new()).unwrap_err();
    assert!(
        matches!(&error, UploadError::Folder { path, source }
            if path == "kalender" && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
    assert_eq!(fake.calls().last(), Some(&Call::Mkdir(s("kalender"))));
}

#[test]
fn a_read_only_folder_refuses_the_first_files_temp_file() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender").read_only("kalender");
    let error = mirror(&mut fake, "kalender", dir.path(), &mut UploadMap::new()).unwrap_err();
    let expected_name = format!("{A}.json");
    assert!(
        matches!(&error, UploadError::File { name, source }
            if *name == expected_name && source.kind == RemoteErrorKind::PermissionDenied),
        "{error:?}"
    );
}

/// A remote folder `kalender` with `blocker` at `path` (a folder, or a symlink to the file `elsewhere.json`).
fn blocked(path: &str, symlink: bool) -> FakeRemote {
    let fake = FakeRemote::new().file("kalender/elsewhere.json", b"theirs");
    if symlink {
        fake.symlink(path, "elsewhere.json")
    } else {
        fake.dir(path)
    }
}

#[rstest]
#[case::a_symlink_named_like_the_file("kalender/studios.json", true)]
#[case::a_folder_named_like_the_file("kalender/studios.json", false)]
#[case::a_symlink_named_like_its_temp_file("kalender/.studios.json.tmp", true)]
#[case::a_folder_named_like_its_temp_file("kalender/.studios.json.tmp", false)]
fn a_remote_entry_not_a_regular_file_where_a_file_goes_up_stops_the_run_before_any_write(
    #[case] path: &str,
    #[case] symlink: bool,
) {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = blocked(path, symlink);
    let mut map = UploadMap::new();
    let error = mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap_err();
    let blocker = path.trim_start_matches("kalender/");
    let expected = RemoteError::new(RemoteErrorKind::Failure, format!("{blocker} is not a regular file"));
    assert!(
        matches!(&error, UploadError::File { name, source } if name == "studios.json" && *source == expected),
        "{error:?}"
    );
    assert_eq!(
        fake.calls(),
        [Call::ExistsDir(s("kalender")), Call::List(s("kalender"))]
    );
    assert_eq!(fake.bytes("kalender/elsewhere.json"), Some(&b"theirs"[..]));
    assert!(map.is_empty());
}

#[test]
fn a_regular_file_named_like_the_temp_file_is_written_over() {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = FakeRemote::new().file("kalender/.studios.json.tmp", b"half");
    mirror(&mut fake, "kalender", dir.path(), &mut UploadMap::new()).unwrap();
    assert_eq!(fake.bytes("kalender/studios.json"), Some(&b"<studios.json>"[..]));
}

#[test]
fn a_stale_file_removed_meanwhile_is_no_failure_and_not_counted() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new()
        .file(&format!("kalender/{GONE}.json"), b"old")
        .file(&format!("kalender/{GONE}.ics"), b"old")
        .fail_path(
            &format!("kalender/{GONE}.ics"),
            RemoteErrorKind::NoSuchFile,
            "No such file",
        );
    let report = mirror(&mut fake, "kalender", dir.path(), &mut UploadMap::new()).unwrap();
    assert_eq!(report.removed, 1);
    assert_eq!(fake.kind(&format!("kalender/{GONE}.json")), None);
    assert_eq!(
        fake.calls().last(),
        Some(&Call::Remove(format!("kalender/{GONE}.json")))
    );
}
