//! Writing with rest days (ADR 0028): what a changed set rewrites.

use std::fs;
use std::time::SystemTime;

use jiff::civil::Weekday;

use super::tests::{FIRST, LAST, calendar, folder, mtime, names};
use super::*;

#[test]
fn a_changed_set_rewrites_every_json_and_ics_and_no_html_and_the_same_set_nothing() {
    let (_dir, folder) = folder();
    let calendars = [calendar(1, &[(60, 120)]), calendar(2, &[])];
    write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars).unwrap();
    // An old mtime, so that a rewrite shows without waiting for the clock to move on.
    let old = SystemTime::UNIX_EPOCH;
    for name in names(&folder) {
        let file = fs::OpenOptions::new().write(true).open(folder.join(name)).unwrap();
        file.set_modified(old).unwrap();
    }
    let rest = RestDays::NONE.with(Weekday::Monday, true);

    let written = write_calendars(&folder, FIRST, LAST, rest, &calendars).unwrap();

    assert_eq!(
        written,
        Written {
            studios: 2,
            changed: 6,
            removed: 0
        }
    );
    for name in names(&folder) {
        let rewritten = mtime(&folder.join(&name)) != old;
        let html = std::path::Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "html");
        assert_eq!(rewritten, !html, "{name}");
    }
    let again = write_calendars(&folder, FIRST, LAST, rest, &calendars).unwrap();
    assert_eq!(again.changed, 0);
}
