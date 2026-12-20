//! The combined calendar's files `studios.html` and `studios.json` (ADR 0026, amendment).

use std::fs;
use std::time::SystemTime;

use super::tests::{FIRST, LAST, calendar, folder, mtime, names, path};
use super::*;
use crate::{COMBINED_STEM, combined};

fn combined_path(folder: &Path, extension: &str) -> PathBuf {
    folder.join(format!("{COMBINED_STEM}.{extension}"))
}

fn named(n: u128, name: &str, busy: &[(u16, u16)]) -> StudioCalendar {
    StudioCalendar {
        name: name.to_string(),
        ..calendar(n, busy)
    }
}

#[test]
fn the_combined_files_are_written_with_the_studios_names_and_the_split_days() {
    let (_dir, folder) = folder();
    let calendars = [named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[(660, 780)])];
    write_calendars(&folder, FIRST, LAST, &calendars).unwrap();
    let names = ["Studio 1".to_string(), "Studio 2".to_string()];
    let expected = render_json(FIRST, LAST, &names, &combined(&calendars));
    assert_eq!(fs::read_to_string(combined_path(&folder, "json")).unwrap(), expected);
    assert!(expected.contains(r#"["11:00","12:00",[0,1]]"#), "{expected}");
    assert_eq!(
        fs::read_to_string(combined_path(&folder, "html")).unwrap(),
        render_html("studios.json")
    );
}

#[test]
fn a_studios_own_json_names_only_itself() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        &[named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let json = fs::read_to_string(path(&folder, 2, "json")).unwrap();
    assert!(json.contains(r#""studios":["Studio 2"]"#), "{json}");
    let json = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(
        json.contains(r#""studios":["Studio 1"]"#) && json.contains(r#"["10:00","12:00",[0]]"#),
        "{json}"
    );
}

#[test]
fn a_second_run_changes_none_of_the_combined_files() {
    let (_dir, folder) = folder();
    let calendars = [named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[])];
    write_calendars(&folder, FIRST, LAST, &calendars).unwrap();
    let old = SystemTime::UNIX_EPOCH;
    for extension in ["json", "html"] {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(combined_path(&folder, extension))
            .unwrap();
        file.set_modified(old).unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, &calendars).unwrap();
    assert_eq!(written.changed, 0);
    for extension in ["json", "html"] {
        assert_eq!(mtime(&combined_path(&folder, extension)), old, "{extension}");
    }
}

#[test]
fn a_rename_rewrites_the_studios_json_and_the_combined_json_but_no_html() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        &[named(1, "Studio 1", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let written = write_calendars(
        &folder,
        FIRST,
        LAST,
        &[named(1, "Atelier", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    assert_eq!(written.changed, 2);
    let own = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(own.contains(r#""studios":["Atelier"]"#), "{own}");
    let all = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(all.contains(r#""studios":["Atelier","Studio 2"]"#), "{all}");
    let untouched = fs::read_to_string(path(&folder, 2, "json")).unwrap();
    assert!(untouched.contains(r#""studios":["Studio 2"]"#), "{untouched}");
}

#[test]
fn the_stale_rule_keeps_the_combined_files() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        &[named(1, "Studio 1", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let written = write_calendars(&folder, FIRST, LAST, &[named(1, "Studio 1", &[])]).unwrap();
    assert_eq!(written.removed, 2);
    assert!(combined_path(&folder, "html").is_file());
    assert!(combined_path(&folder, "json").is_file());
}

#[test]
fn no_studios_still_write_both_files_with_an_empty_studios_list_and_busy() {
    let (_dir, folder) = folder();
    let written = write_calendars(&folder, FIRST, LAST, &[]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 0,
            changed: 2,
            removed: 0
        }
    );
    assert_eq!(names(&folder), ["studios.html", "studios.json"]);
    let json = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(json.ends_with(r#""studios":[],"busy":{}}"#), "{json}");
}

#[test]
fn one_studio_still_gets_a_combined_calendar_naming_it() {
    let (_dir, folder) = folder();
    write_calendars(&folder, FIRST, LAST, &[named(1, "Studio 1", &[(60, 120)])]).unwrap();
    let json = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(
        json.contains(r#""studios":["Studio 1"]"#) && json.contains(r#"["01:00","02:00",[0]]"#),
        "{json}"
    );
}

#[test]
fn a_temp_file_of_the_combined_calendar_left_over_is_removed() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    for name in [".studios.json.tmp", ".studios.html.tmp"] {
        fs::write(folder.join(name), "half").unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, &[]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 0,
            changed: 2,
            removed: 2
        }
    );
    assert_eq!(names(&folder), ["studios.html", "studios.json"]);
}

#[test]
fn a_directory_named_like_a_combined_file_is_an_error_and_stays() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let blocked = combined_path(&folder, "json");
    fs::create_dir(&blocked).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, &[]).unwrap_err();
    assert!(
        matches!(error, WebsiteError::NotAFile(ref p) if *p == blocked),
        "{error}"
    );
    assert!(blocked.is_dir());
}
