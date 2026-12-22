use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use jiff::civil::{Date, date};
use oh3_core::{DayBusy, RestDays, StudioEntry, StudioId, TimeRange};
use rstest::rstest;
use tempfile::TempDir;
use uuid::Uuid;

use super::*;
use crate::ics::{render_combined_ics, render_studio_ics};
use crate::{FOLDER_NAME, file_stem, render_html, render_json};

pub(super) const FIRST: Date = date(2026, 12, 20);
pub(super) const LAST: Date = date(2027, 12, 20);

pub(super) fn studio(n: u128) -> StudioId {
    StudioId(Uuid::from_u128(n))
}

pub(super) fn calendar(n: u128, busy: &[(u16, u16)]) -> StudioCalendar {
    let parts = busy.iter().map(|&(from, until)| DayBusy { from, until }).collect();
    let midnight = oh3_core::day_range(date(2026, 12, 21)).start();
    let entries = busy
        .iter()
        .map(|&(from, until)| {
            let at = |minutes: u16| {
                midnight
                    .checked_add(jiff::Span::new().minutes(i64::from(minutes)))
                    .unwrap()
            };
            StudioEntry {
                time: TimeRange::new(at(from), at(until)).unwrap(),
                kind: None,
            }
        })
        .collect();
    let days = if busy.is_empty() {
        BTreeMap::new()
    } else {
        BTreeMap::from([(date(2026, 12, 21), parts)])
    };
    StudioCalendar {
        studio: studio(n),
        name: format!("Studio {n}"),
        color: "#ff9500".to_string(),
        text: "#000000".to_string(),
        days,
        entries,
    }
}

pub(super) fn path(folder: &Path, n: u128, extension: &str) -> PathBuf {
    folder.join(format!("{}.{extension}", file_stem(studio(n))))
}

pub(super) fn mtime(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

pub(super) fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A folder `website` in a temp dir, whose parent exists.
pub(super) fn folder() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join(FOLDER_NAME);
    (dir, folder)
}

#[test]
fn the_first_run_writes_three_files_per_studio_and_the_combined_three_and_creates_the_folder() {
    let (_dir, folder) = folder();
    let written = write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[calendar(1, &[(60, 120)]), calendar(2, &[])],
    )
    .unwrap();
    assert_eq!(
        written,
        Written {
            studios: 2,
            changed: 9,
            removed: 0
        }
    );
    assert_eq!(names(&folder).len(), 9);
    let ics = fs::read_to_string(path(&folder, 1, "ics")).unwrap();
    assert_eq!(
        ics,
        render_studio_ics(FIRST, LAST, RestDays::NONE, &calendar(1, &[(60, 120)]))
    );
    assert!(ics.contains("DTSTART:20261221T000000Z"), "{ics}");
    let combined = fs::read_to_string(folder.join("studios.ics")).unwrap();
    assert_eq!(
        combined,
        render_combined_ics(
            FIRST,
            LAST,
            RestDays::NONE,
            &[calendar(1, &[(60, 120)]), calendar(2, &[])]
        )
    );
    let json = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert_eq!(
        json,
        render_json(FIRST, LAST, RestDays::NONE, &[calendar(1, &[(60, 120)])])
    );
    assert!(
        json.contains(r#""busy":{"2026-12-21":[["01:00","02:00",0]]}"#),
        "{json}"
    );
    let html = fs::read_to_string(path(&folder, 2, "html")).unwrap();
    assert_eq!(html, render_html(&format!("{}.json", file_stem(studio(2)))));
}

#[test]
fn a_second_run_with_the_same_input_changes_nothing() {
    let (_dir, folder) = folder();
    let calendars = [calendar(1, &[(60, 120)]), calendar(2, &[])];
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    // An old mtime, so that a rewrite shows without waiting for the clock to move on.
    let old = SystemTime::UNIX_EPOCH;
    for extension in ["json", "html", "ics"] {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(path(&folder, 1, extension))
            .unwrap();
        file.set_modified(old).unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 2,
            changed: 0,
            removed: 0
        }
    );
    for extension in ["json", "html", "ics"] {
        assert_eq!(mtime(&path(&folder, 1, extension)), old, "{extension}");
    }
}

#[test]
fn a_changed_day_rewrites_only_that_studios_json_and_ics_and_the_combined_two() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[calendar(1, &[(60, 120)]), calendar(2, &[(60, 120)])],
    )
    .unwrap();
    let written = write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[calendar(1, &[(60, 180)]), calendar(2, &[(60, 120)])],
    )
    .unwrap();
    assert_eq!(
        written,
        Written {
            studios: 2,
            changed: 4,
            removed: 0
        }
    );
    let json = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(json.contains(r#"["01:00","03:00",0]"#), "{json}");
    let ics = fs::read_to_string(path(&folder, 1, "ics")).unwrap();
    assert!(ics.contains("DTEND:20261221T020000Z"), "{ics}");
    assert_eq!(names(&folder).len(), 9, "no temp file is left");
}

#[test]
fn a_new_range_rewrites_the_json() {
    let (_dir, folder) = folder();
    let calendars = [calendar(1, &[])];
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    let written = write_calendars(
        &folder,
        date(2026, 12, 21),
        date(2027, 12, 21),
        RestDays::NONE,
        &calendars,
    )
    .unwrap();
    assert_eq!(written.changed, 2, "the studio's JSON and the combined one");
    assert!(
        fs::read_to_string(path(&folder, 1, "json"))
            .unwrap()
            .contains(r#""from":"2026-12-21""#)
    );
}

#[test]
fn a_dropped_studios_three_files_are_removed() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[calendar(1, &[]), calendar(2, &[])],
    )
    .unwrap();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 1,
            changed: 1,
            removed: 3
        }
    );
    assert_eq!(
        names(&folder),
        [
            format!("{}.html", file_stem(studio(1))),
            format!("{}.ics", file_stem(studio(1))),
            format!("{}.json", file_stem(studio(1))),
            "studios.html".to_string(),
            "studios.ics".to_string(),
            "studios.json".to_string(),
        ]
    );
}

#[test]
fn foreign_files_stay() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let stale = file_stem(studio(9));
    let foreign = [
        "index.html".to_string(),
        "notes.ics".to_string(),
        format!("{stale}.ics.bak"),
        format!(".{stale}.ics.txt"),
        "studio-1.json".to_string(),
        format!("{stale}.txt"),
        format!("{stale}.json.bak"),
        format!("{}.json", stale.to_uppercase()),
        format!("x{stale}.json"),
        format!(".{stale}.txt.tmp"),
        format!("{stale}.json.tmp"),
        "studio-0193b3c4-8f5e-7a3b-9c4d-123456789abg.json".to_string(),
        "studio-0193b3c48f5e7a3b9c4d123456789abc.json".to_string(),
    ];
    for name in &foreign {
        fs::write(folder.join(name), "mine").unwrap();
    }
    fs::create_dir(folder.join(format!("{stale}.html"))).unwrap();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap();
    assert_eq!(written.removed, 0);
    for name in &foreign {
        assert_eq!(fs::read_to_string(folder.join(name)).unwrap(), "mine", "{name}");
    }
    assert!(folder.join(format!("{stale}.html")).is_dir());
}

#[cfg(unix)]
#[test]
fn a_symlink_named_like_a_dropped_studios_file_stays() {
    let (dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let target = dir.path().join("target.json");
    fs::write(&target, "mine").unwrap();
    let link = path(&folder, 9, "json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let tmp_link = folder.join(format!(".{}.json.tmp", file_stem(studio(9))));
    std::os::unix::fs::symlink(&target, &tmp_link).unwrap();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap();
    assert_eq!(written.removed, 0);
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert!(fs::symlink_metadata(&tmp_link).unwrap().file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
}

#[test]
fn a_temp_file_of_ours_left_over_is_removed() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let ours = [
        format!(".{}.json.tmp", file_stem(studio(1))),
        format!(".{}.html.tmp", file_stem(studio(9))),
        format!(".{}.ics.tmp", file_stem(studio(9))),
        format!(".{}.ics.tmp", file_stem(studio(1))),
        ".studios.ics.tmp".to_string(),
    ];
    for name in &ours {
        fs::write(folder.join(name), "half").unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[(60, 120)])]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 1,
            changed: 6,
            removed: 5
        }
    );
    assert_eq!(names(&folder).len(), 6);
}

#[test]
fn a_missing_folder_is_created() {
    let (_dir, folder) = folder();
    assert!(!folder.exists());
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap();
    assert!(folder.is_dir());
}

#[test]
fn a_missing_parent_is_an_error_and_creates_nothing() {
    let (dir, _) = folder();
    let folder = dir.path().join("missing").join(FOLDER_NAME);
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap_err();
    assert!(matches!(error, WebsiteError::Io { .. }), "{error}");
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn a_file_where_the_folder_should_be_is_an_error_and_stays() {
    let (_dir, folder) = folder();
    fs::write(&folder, "mine").unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap_err();
    assert!(
        matches!(error, WebsiteError::NotAFolder(ref p) if *p == folder),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&folder).unwrap(), "mine");
}

#[test]
fn an_error_names_the_path() {
    let (dir, _) = folder();
    let folder = dir.path().join("missing").join(FOLDER_NAME);
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap_err();
    assert!(error.to_string().contains("missing"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_symlink_named_like_a_current_studios_file_is_an_error_and_stays() {
    let (dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let target = dir.path().join("target.json");
    fs::write(&target, "mine").unwrap();
    let link = path(&folder, 1, "json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[(60, 120)])]).unwrap_err();
    assert!(matches!(error, WebsiteError::NotAFile(ref p) if *p == link), "{error}");
    assert!(error.to_string().contains("studio-"), "{error}");
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
}

#[test]
fn a_directory_named_like_a_current_studios_file_is_an_error_and_stays() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let blocked = path(&folder, 1, "html");
    fs::create_dir(&blocked).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap_err();
    assert!(
        matches!(error, WebsiteError::NotAFile(ref p) if *p == blocked),
        "{error}"
    );
    assert!(blocked.is_dir());
}

#[test]
fn a_stale_ics_of_a_dropped_studio_is_removed_with_its_temp_file_and_a_foreign_ics_stays() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let stale = [
        format!("{}.ics", file_stem(studio(9))),
        format!(".{}.ics.tmp", file_stem(studio(9))),
        ".studios.ics.tmp".to_string(),
    ];
    for name in &stale {
        fs::write(folder.join(name), "old").unwrap();
    }
    fs::write(folder.join("notes.ics"), "mine").unwrap();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap();
    assert_eq!(written.removed, 3);
    for name in &stale {
        assert!(!folder.join(name).exists(), "{name}");
    }
    assert_eq!(fs::read_to_string(folder.join("notes.ics")).unwrap(), "mine");
}

#[cfg(unix)]
#[test]
fn a_symlink_named_like_a_current_studios_ics_is_an_error_and_stays() {
    let (dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let target = dir.path().join("target.ics");
    fs::write(&target, "mine").unwrap();
    let link = path(&folder, 1, "ics");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[(60, 120)])]).unwrap_err();
    assert!(matches!(error, WebsiteError::NotAFile(ref p) if *p == link), "{error}");
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
}

#[cfg(unix)]
#[test]
fn a_symlink_named_studios_ics_is_an_error_and_stays_also_without_studios() {
    let (dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let target = dir.path().join("target.ics");
    fs::write(&target, "mine").unwrap();
    let link = folder.join("studios.ics");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap_err();
    assert!(matches!(error, WebsiteError::NotAFile(ref p) if *p == link), "{error}");
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
}

#[test]
fn a_directory_named_studios_ics_is_an_error_and_stays() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let blocked = folder.join("studios.ics");
    fs::create_dir(&blocked).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[calendar(1, &[])]).unwrap_err();
    assert!(
        matches!(error, WebsiteError::NotAFile(ref p) if *p == blocked),
        "{error}"
    );
    assert!(blocked.is_dir());
}

#[rstest]
#[case::a_studio_html("studio-0193f4a2-7b3c-7d4e-8f5a-abcdef012345.html", true)]
#[case::a_studio_json("studio-0193f4a2-7b3c-7d4e-8f5a-abcdef012345.json", true)]
#[case::a_studio_ics("studio-0193f4a2-7b3c-7d4e-8f5a-abcdef012345.ics", true)]
#[case::the_combined_html("studios.html", true)]
#[case::the_combined_json("studios.json", true)]
#[case::the_combined_ics("studios.ics", true)]
#[case::an_uppercase_uuid("studio-0193F4A2-7B3C-7D4E-8F5A-ABCDEF012345.html", false)]
#[case::a_uuid_without_hyphens("studio-0193f4a27b3c7d4e8f5aabcdef012345.json", false)]
#[case::not_a_uuid("studio-notauuid.html", false)]
#[case::another_extension_of_a_studio("studio-0193f4a2-7b3c-7d4e-8f5a-abcdef012345.css", false)]
#[case::another_extension_of_the_combined("studios.css", false)]
#[case::our_temp_file("studios.json.tmp", false)]
#[case::our_hidden_temp_file(".studios.json.tmp", false)]
#[case::a_foreign_name("index.html", false)]
fn is_generated_is_true_exactly_for_the_names_written(#[case] name: &str, #[case] expected: bool) {
    assert_eq!(is_generated(name), expected, "{name}");
}

#[test]
fn is_generated_is_true_for_the_names_of_file_stem() {
    let stem = file_stem(studio(7));
    for extension in ["html", "json", "ics"] {
        assert!(is_generated(&format!("{stem}.{extension}")), "{stem}.{extension}");
    }
}
