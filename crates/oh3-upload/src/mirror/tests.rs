use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use rstest::rstest;
use tempfile::TempDir;

use super::*;
use crate::fake::{Call, FakeRemote};

const A: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-00000000000a";
const GONE: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-0000000000ff";

/// The local files of studio A and the combined three, each with `<its name>` as bytes.
pub(super) fn local_names() -> Vec<String> {
    [A, "studios"]
        .iter()
        .flat_map(|stem| ["html", "json", "ics"].map(|extension| format!("{stem}.{extension}")))
        .collect()
}

pub(super) fn local_dir(names: &[String]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        fs::write(dir.path().join(name), format!("<{name}>")).unwrap();
    }
    dir
}

/// The upload order of `local_names()`.
fn ordered() -> Vec<String> {
    ["json", "ics", "html"]
        .iter()
        .flat_map(|extension| [A, "studios"].map(|stem| format!("{stem}.{extension}")))
        .collect()
}

pub(super) fn mirror(
    fake: &mut FakeRemote,
    folder: &str,
    dir: &Path,
    map: &mut UploadMap,
) -> Result<Report, UploadError> {
    run(
        fake,
        folder,
        dir,
        map,
        Instant::now() + Duration::from_secs(3600),
        &Instant::now,
    )
}

pub(super) fn s(text: &str) -> String {
    text.to_string()
}

/// The two calls of one file's upload into `folder` (`""` for the login folder).
fn upload_calls(folder: &str, name: &str) -> [Call; 2] {
    let (tmp, target) = if folder.is_empty() {
        (format!(".{name}.tmp"), s(name))
    } else {
        (format!("{folder}/.{name}.tmp"), format!("{folder}/{name}"))
    };
    [Call::Write(tmp.clone()), Call::PosixRename(tmp, target)]
}

pub(super) fn held(map: &UploadMap) -> BTreeSet<String> {
    map.0.keys().cloned().collect()
}

#[rstest]
#[case::the_login_folder("", "studios.json", &[], ".")]
#[case::only_spaces("   ", "studios.json", &[], ".")]
#[case::a_relative_folder("kalender", "kalender/studios.json", &["kalender"], "kalender")]
#[case::an_absolute_folder_with_a_slash_at_the_end(
    "/html/kalender/",
    "/html/kalender/studios.json",
    &["/html", "/html/kalender"],
    "/html/kalender"
)]
#[case::the_root("/", "/studios.json", &[], "/")]
#[case::an_empty_level("a//b", "a/b/studios.json", &["a", "a/b"], "a/b")]
#[case::dot(".", "./studios.json", &["."], ".")]
#[case::dot_dot_and_on("../up", "../up/studios.json", &["..", "../up"], "../up")]
fn a_folder_joins_names_and_has_its_levels(
    #[case] text: &str,
    #[case] file: &str,
    #[case] levels: &[&str],
    #[case] path: &str,
) {
    let folder = Folder::parse(text);
    assert_eq!(folder.file("studios.json"), file);
    assert_eq!(folder.levels(), levels);
    assert_eq!(folder.path(), path);
}

#[test]
fn a_run_uploads_json_then_ics_then_html_by_temp_file_and_rename_then_removes_the_stale() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new()
        .file(&format!("kalender/{GONE}.html"), b"old")
        .file("kalender/.studios.ics.tmp", b"half")
        .file("kalender/index.html", b"theirs");
    let mut map = UploadMap::new();
    let result = mirror(&mut fake, "kalender", dir.path(), &mut map);
    let mut expected = vec![Call::ExistsDir(s("kalender")), Call::List(s("kalender"))];
    expected.extend(ordered().iter().flat_map(|name| upload_calls("kalender", name)));
    expected.push(Call::Remove(format!("kalender/{GONE}.html")));
    assert_eq!(fake.calls(), expected);
    let report = result.unwrap();
    assert_eq!(
        report,
        Report {
            uploaded: 6,
            removed: 1
        }
    );
    for name in local_names() {
        assert_eq!(
            fake.bytes(&format!("kalender/{name}")),
            Some(format!("<{name}>").as_bytes())
        );
    }
    assert_eq!(fake.bytes("kalender/index.html"), Some(&b"theirs"[..]));
    assert_eq!(held(&map), local_names().into_iter().collect());
}

#[test]
fn a_leftover_temp_file_of_a_file_not_going_up_is_removed() {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = FakeRemote::new()
        .file("studios.json", b"<studios.json>")
        .file(".studios.ics.tmp", b"half");
    let mut map = UploadMap::new();
    map.record("studios.json", b"<studios.json>");
    let report = mirror(&mut fake, "", dir.path(), &mut map).unwrap();
    assert_eq!(fake.calls(), [Call::List(s(".")), Call::Remove(s(".studios.ics.tmp"))]);
    assert_eq!(
        report,
        Report {
            uploaded: 0,
            removed: 1
        }
    );
}

#[test]
fn a_missing_nested_folder_is_made_level_by_level() {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = FakeRemote::new().dir("/html");
    let result = mirror(&mut fake, "/html/kalender/2027", dir.path(), &mut UploadMap::new());
    assert_eq!(
        fake.calls()[..6],
        [
            Call::ExistsDir(s("/html")),
            Call::ExistsDir(s("/html/kalender")),
            Call::Mkdir(s("/html/kalender")),
            Call::ExistsDir(s("/html/kalender/2027")),
            Call::Mkdir(s("/html/kalender/2027")),
            Call::List(s("/html/kalender/2027")),
        ]
    );
    result.unwrap();
    assert_eq!(
        fake.bytes("/html/kalender/2027/studios.json"),
        Some(&b"<studios.json>"[..])
    );
}

#[test]
fn a_symlinked_web_root_counts_as_a_folder_and_the_files_land_behind_it() {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = FakeRemote::new()
        .dir("/var/www/htdocs")
        .symlink("/html", "/var/www/htdocs");
    let result = mirror(&mut fake, "/html/kalender", dir.path(), &mut UploadMap::new());
    assert_eq!(
        fake.calls()[..4],
        [
            Call::ExistsDir(s("/html")),
            Call::ExistsDir(s("/html/kalender")),
            Call::Mkdir(s("/html/kalender")),
            Call::List(s("/html/kalender")),
        ]
    );
    result.unwrap();
    assert_eq!(
        fake.bytes("/var/www/htdocs/kalender/studios.json"),
        Some(&b"<studios.json>"[..])
    );
}

#[test]
fn the_login_folder_is_neither_checked_nor_made() {
    let dir = local_dir(&[s("studios.json")]);
    let mut fake = FakeRemote::new();
    let result = mirror(&mut fake, "", dir.path(), &mut UploadMap::new());
    let mut expected = vec![Call::List(s("."))];
    expected.extend(upload_calls("", "studios.json"));
    assert_eq!(fake.calls(), expected);
    result.unwrap();
    assert_eq!(fake.bytes("/home/oh3/studios.json"), Some(&b"<studios.json>"[..]));
}

#[test]
fn a_second_run_with_the_same_files_uploads_nothing() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let mut map = UploadMap::new();
    mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    fake.clear_calls();
    let report = mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    assert_eq!(
        fake.calls(),
        [Call::ExistsDir(s("kalender")), Call::List(s("kalender"))]
    );
    assert_eq!(
        report,
        Report {
            uploaded: 0,
            removed: 0
        }
    );
}

#[test]
fn a_changed_file_goes_up_alone_in_the_next_run() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let mut map = UploadMap::new();
    mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    fs::write(dir.path().join("studios.ics"), "changed").unwrap();
    fake.clear_calls();
    let report = mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    assert_eq!(fake.calls()[2..], upload_calls("kalender", "studios.ics"));
    assert_eq!(fake.bytes("kalender/studios.ics"), Some(&b"changed"[..]));
    assert_eq!(
        report,
        Report {
            uploaded: 1,
            removed: 0
        }
    );
}

#[test]
fn a_file_removed_on_the_server_goes_up_again_in_the_next_run() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let mut map = UploadMap::new();
    mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    fake.remove("kalender/studios.html").unwrap();
    fake.clear_calls();
    let report = mirror(&mut fake, "kalender", dir.path(), &mut map).unwrap();
    assert_eq!(fake.calls()[2..], upload_calls("kalender", "studios.html"));
    assert_eq!(fake.bytes("kalender/studios.html"), Some(&b"<studios.html>"[..]));
    assert_eq!(
        report,
        Report {
            uploaded: 1,
            removed: 0
        }
    );
}

#[test]
fn without_posix_rename_the_old_file_is_removed_then_renamed_onto_also_when_it_was_missing() {
    let dir = local_dir(&[s("studios.json"), s("studios.ics")]);
    let mut fake = FakeRemote::new().without_posix_rename().file("studios.json", b"old");
    let mut map = UploadMap::new();
    let result = mirror(&mut fake, "", dir.path(), &mut map);
    let mut expected = vec![Call::List(s("."))];
    for name in ["studios.json", "studios.ics"] {
        let tmp = format!(".{name}.tmp");
        expected.extend([
            Call::Write(tmp.clone()),
            Call::PosixRename(tmp.clone(), s(name)),
            Call::Remove(s(name)),
            Call::Rename(tmp, s(name)),
        ]);
    }
    assert_eq!(fake.calls(), expected);
    result.unwrap();
    assert_eq!(fake.bytes("studios.json"), Some(&b"<studios.json>"[..]));
    assert_eq!(fake.bytes("studios.ics"), Some(&b"<studios.ics>"[..]));
    assert_eq!(held(&map), BTreeSet::from([s("studios.ics"), s("studios.json")]));
}

/// A clock that reads `start` plus one second more at each reading.
fn ticking(start: Instant) -> impl Fn() -> Instant {
    let readings = Cell::new(0);
    move || {
        let reading = readings.get();
        readings.set(reading + 1);
        start + Duration::from_secs(reading)
    }
}

#[rstest]
#[case::before_the_first_call(0)]
#[case::after_one_call(1)]
#[case::in_the_uploads(5)]
fn the_deadline_stops_the_run_before_the_next_call(#[case] calls: u64) {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let start = Instant::now();
    let now = ticking(start);
    let mut map = UploadMap::new();
    let deadline = start + Duration::from_secs(calls);
    let error = run(&mut fake, "kalender", dir.path(), &mut map, deadline, &now).unwrap_err();
    assert!(matches!(error, UploadError::Timeout), "{error:?}");
    assert_eq!(fake.calls().len(), usize::try_from(calls).unwrap());
}

#[test]
fn a_clock_just_short_of_the_deadline_lets_the_run_finish() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let deadline = Instant::now() + Duration::from_secs(3600);
    let just_before = deadline.checked_sub(Duration::from_nanos(1)).unwrap();
    let now = || just_before;
    let report = run(&mut fake, "kalender", dir.path(), &mut UploadMap::new(), deadline, &now).unwrap();
    assert_eq!(report.uploaded, 6);
}

#[test]
fn a_clock_at_the_deadline_makes_no_call() {
    let dir = local_dir(&local_names());
    let mut fake = FakeRemote::new().dir("kalender");
    let deadline = Instant::now();
    let error = run(
        &mut fake,
        "kalender",
        dir.path(),
        &mut UploadMap::new(),
        deadline,
        &|| deadline,
    )
    .unwrap_err();
    assert!(matches!(error, UploadError::Timeout), "{error:?}");
    assert_eq!(fake.calls(), []);
}

#[test]
fn foreign_local_files_and_folders_are_not_uploaded() {
    let dir = local_dir(&[
        s("studios.json"),
        s("index.html"),
        s(".studios.json.tmp"),
        s("notes.txt"),
    ]);
    fs::create_dir(dir.path().join(format!("{A}.html"))).unwrap();
    let mut fake = FakeRemote::new();
    let report = mirror(&mut fake, "", dir.path(), &mut UploadMap::new()).unwrap();
    assert_eq!(report.uploaded, 1);
    assert_eq!(fake.calls()[1..], upload_calls("", "studios.json"));
}

#[cfg(unix)]
#[test]
fn a_local_symlink_with_a_generated_name_is_skipped() {
    let dir = local_dir(&[s("studios.ics")]);
    let elsewhere = dir.path().join("elsewhere.json");
    fs::write(&elsewhere, "not ours").unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.path().join("studios.json")).unwrap();
    let mut fake = FakeRemote::new();
    mirror(&mut fake, "", dir.path(), &mut UploadMap::new()).unwrap();
    assert_eq!(fake.calls()[1..], upload_calls("", "studios.ics"));
    assert_eq!(fake.kind("studios.json"), None);
}

/// A sparse file of `len` bytes: no `len` bytes are written.
fn sized(dir: &Path, name: &str, len: u64) {
    fs::File::create(dir.join(name)).unwrap().set_len(len).unwrap();
}

#[test]
fn a_local_file_larger_than_8_mib_is_a_local_error_before_any_call() {
    let dir = local_dir(&[s("studios.json")]);
    sized(dir.path(), "studios.html", 8 * 1024 * 1024 + 1);
    let mut fake = FakeRemote::new();
    let error = mirror(&mut fake, "", dir.path(), &mut UploadMap::new()).unwrap_err();
    assert!(
        matches!(&error, UploadError::Local { path, .. } if *path == dir.path().join("studios.html")),
        "{error:?}"
    );
    assert_eq!(fake.calls(), []);
}

#[test]
fn a_local_file_of_8_mib_goes_up() {
    let dir = local_dir(&[]);
    sized(dir.path(), "studios.html", 8 * 1024 * 1024);
    let mut fake = FakeRemote::new();
    mirror(&mut fake, "", dir.path(), &mut UploadMap::new()).unwrap();
    assert_eq!(fake.bytes("studios.html").map(<[u8]>::len), Some(8 * 1024 * 1024));
}

#[test]
fn a_missing_local_folder_is_a_local_error_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("website");
    let mut fake = FakeRemote::new();
    let error = mirror(&mut fake, "", &missing, &mut UploadMap::new()).unwrap_err();
    assert!(
        matches!(&error, UploadError::Local { path, .. } if *path == missing),
        "{error:?}"
    );
    assert_eq!(fake.calls(), []);
}
