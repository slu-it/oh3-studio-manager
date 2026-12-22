//! The combined calendar's files `studios.html`, `studios.json` and `studios.ics` (ADR 0026, amendment).

use std::fs;
use std::time::SystemTime;

use super::tests::{FIRST, LAST, calendar, folder, mtime, names, path};
use super::*;
use crate::COMBINED_STEM;
use crate::ics::render_combined_ics;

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
fn the_combined_files_are_written_with_every_studio_and_its_items() {
    let (_dir, folder) = folder();
    let calendars = [named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[(660, 780)])];
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    let expected = render_json(FIRST, LAST, RestDays::NONE, &calendars);
    assert_eq!(fs::read_to_string(combined_path(&folder, "json")).unwrap(), expected);
    assert!(
        expected.contains(r#""2026-12-21":[["10:00","12:00",0],["11:00","13:00",1]]"#),
        "{expected}"
    );
    assert_eq!(
        fs::read_to_string(combined_path(&folder, "html")).unwrap(),
        render_html("studios.json")
    );
    assert_eq!(
        fs::read_to_string(combined_path(&folder, "ics")).unwrap(),
        render_combined_ics(FIRST, LAST, RestDays::NONE, &calendars)
    );
}

#[test]
fn a_studios_own_json_names_only_itself() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let json = fs::read_to_string(path(&folder, 2, "json")).unwrap();
    assert!(json.contains(r#""studios":[{"name":"Studio 2","#), "{json}");
    assert!(json.contains(r#""busy":{}"#), "{json}");
    let json = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(
        json.contains(r#""studios":[{"name":"Studio 1","#)
            && json.contains(r#""busy":{"2026-12-21":[["10:00","12:00",0]]}"#),
        "{json}"
    );
}

#[test]
fn a_second_run_changes_none_of_the_combined_files() {
    let (_dir, folder) = folder();
    let calendars = [named(1, "Studio 1", &[(600, 720)]), named(2, "Studio 2", &[])];
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    let old = SystemTime::UNIX_EPOCH;
    for extension in ["json", "html", "ics"] {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(combined_path(&folder, extension))
            .unwrap();
        file.set_modified(old).unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    assert_eq!(written.changed, 0);
    for extension in ["json", "html", "ics"] {
        assert_eq!(mtime(&combined_path(&folder, extension)), old, "{extension}");
    }
}

#[test]
fn a_rename_rewrites_the_studios_json_and_ics_and_the_combined_json_but_no_html() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Studio 1", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let written = write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Atelier", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    assert_eq!(written.changed, 3, "no events, so the combined ics has nothing to say");
    let own = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(own.contains(r#""studios":[{"name":"Atelier","#), "{own}");
    let ics = fs::read_to_string(path(&folder, 1, "ics")).unwrap();
    assert!(ics.contains("\r\nX-WR-CALNAME:Atelier\r\n"), "{ics}");
    let all = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(
        all.contains(r##""studios":[{"name":"Atelier","color":"#ff9500","text":"#000000"},{"name":"Studio 2","##),
        "{all}"
    );
    let untouched = fs::read_to_string(path(&folder, 2, "json")).unwrap();
    assert!(untouched.contains(r#""studios":[{"name":"Studio 2","#), "{untouched}");
}

#[test]
fn a_new_colour_rewrites_the_studios_json_and_ics_and_the_combined_json_but_no_html() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Studio 1", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let blue = StudioCalendar {
        color: "#007aff".to_string(),
        text: "#ffffff".to_string(),
        ..named(1, "Studio 1", &[])
    };
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[blue, named(2, "Studio 2", &[])]).unwrap();
    assert_eq!(written.changed, 3);
    let ics = fs::read_to_string(path(&folder, 1, "ics")).unwrap();
    assert!(ics.contains("\r\nX-APPLE-CALENDAR-COLOR:#007aff\r\n"), "{ics}");
    let own = fs::read_to_string(path(&folder, 1, "json")).unwrap();
    assert!(
        own.contains(r##""studios":[{"name":"Studio 1","color":"#007aff","text":"#ffffff"}]"##),
        "{own}"
    );
    let all = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(
        all.contains(r##""studios":[{"name":"Studio 1","color":"#007aff","text":"#ffffff"},{"name":"Studio 2","##),
        "{all}"
    );
}

#[test]
fn the_stale_rule_keeps_the_combined_files() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Studio 1", &[]), named(2, "Studio 2", &[])],
    )
    .unwrap();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[named(1, "Studio 1", &[])]).unwrap();
    assert_eq!(written.removed, 3);
    assert!(combined_path(&folder, "ics").is_file());
    assert!(combined_path(&folder, "html").is_file());
    assert!(combined_path(&folder, "json").is_file());
}

#[test]
fn no_studios_still_write_both_files_with_an_empty_studios_list_and_busy() {
    let (_dir, folder) = folder();
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 0,
            changed: 3,
            removed: 0
        }
    );
    assert_eq!(names(&folder), ["studios.html", "studios.ics", "studios.json"]);
    assert_eq!(
        fs::read_to_string(combined_path(&folder, "ics")).unwrap(),
        render_combined_ics(FIRST, LAST, RestDays::NONE, &[])
    );
    let json = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(json.ends_with(r#""studios":[],"busy":{}}"#), "{json}");
}

#[test]
fn one_studio_still_gets_a_combined_calendar_naming_it() {
    let (_dir, folder) = folder();
    write_calendars(
        &folder,
        FIRST,
        LAST,
        RestDays::NONE,
        &[named(1, "Studio 1", &[(60, 120)])],
    )
    .unwrap();
    let json = fs::read_to_string(combined_path(&folder, "json")).unwrap();
    assert!(
        json.contains(r#""studios":[{"name":"Studio 1","#) && json.contains(r#"["01:00","02:00",0]"#),
        "{json}"
    );
}

#[test]
fn a_temp_file_of_the_combined_calendar_left_over_is_removed() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    for name in [".studios.json.tmp", ".studios.html.tmp", ".studios.ics.tmp"] {
        fs::write(folder.join(name), "half").unwrap();
    }
    let written = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap();
    assert_eq!(
        written,
        Written {
            studios: 0,
            changed: 3,
            removed: 3
        }
    );
    assert_eq!(names(&folder), ["studios.html", "studios.ics", "studios.json"]);
}

#[test]
fn a_directory_named_like_a_combined_file_is_an_error_and_stays() {
    let (_dir, folder) = folder();
    fs::create_dir(&folder).unwrap();
    let blocked = combined_path(&folder, "json");
    fs::create_dir(&blocked).unwrap();
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &[]).unwrap_err();
    assert!(
        matches!(error, WebsiteError::NotAFile(ref p) if *p == blocked),
        "{error}"
    );
    assert!(blocked.is_dir());
}
