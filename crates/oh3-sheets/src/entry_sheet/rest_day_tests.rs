//! The hint of an entry on a rest day (ADR 0028): which days it names, and where the sheet shows it.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::{Date, Weekday, date};
use oh3_core::{
    BookingStatus, CalendarEntry, EntryDraft, Planning, RestDays, StaffingRole, TimeRange, TypePattern, at,
};
use oh3_ui::directory::Directory;
use oh3_ui::store::{Failure, FailureKind, SaveId};
use oh3_ui::test_support::{booked, click_button, kind as entry_type, type_id};
use rstest::rstest;

use super::super::fields::WARNING_MARGIN;
use super::super::sheet::{PADDING, WINDOW_GAP};
use super::super::tests::{Fixture, working};
use super::booking_tests::{ANNAS, bookings, customers, in_booking};
use super::flow_tests::{edit_sheet, titled};
use super::logic::rest_day_lines;
use super::tests::*;
use super::warning_tests::{STAFFING_TITLE, staffed};
use crate::Known;

const MON: &str = "Montag ist als Ruhetag eingestellt.";
const SUN: &str = "Sonntag ist als Ruhetag eingestellt.";

/// Last Sunday; [`DAY`], today, is a Monday.
const LAST_SUNDAY: Date = date(2026, 12, 13);
const SUNDAY: Date = date(2026, 12, 20);
const NEXT_MONDAY: Date = date(2026, 12, 21);

fn resting(days: &[Weekday]) -> Planning {
    let rest_days = days.iter().fold(RestDays::NONE, |set, day| set.with(*day, true));
    Planning {
        rest_days,
        ..working(1)
    }
}

/// From `start` (day, hour) to `end` (day, hour); hour 24 is the next midnight.
fn kept((from, start): (Date, u8), (to, end): (Date, u8)) -> TimeRange {
    TimeRange::new(at(from, quarter(start, 0)), at(to, quarter(end, 0))).unwrap()
}

/// The shown lines for `draft` with today [`DAY`], the booking 5 of the directory having `status`.
fn lines(
    draft: &EntryDraft,
    kept: Option<TimeRange>,
    planning: Option<Planning>,
    status: BookingStatus,
) -> Vec<String> {
    rust_i18n::set_locale("de");
    let mut directory = Directory::default();
    directory.replace_bookings(vec![booked(5, 1, DAY, status, "", "")]);
    let mut marker = entry_type(2, "Frei", TypePattern::Plain);
    marker.staffing = StaffingRole::Marker;
    let types = [marker];
    let known = Known {
        studios: &[],
        entry_types: &types,
        entries: &[],
        directory: &directory,
        customer_upcoming: None,
        today: DAY,
        planning,
        now: "2026-12-14T12:00:00Z".parse().unwrap(),
    };
    rest_day_lines(draft, kept, &known)
        .into_iter()
        .map(|line| {
            assert_eq!(line.shown, line.spoken);
            line.shown
        })
        .collect()
}

fn draft_on(day: Date) -> EntryDraft {
    EntryDraft {
        date: day,
        ..new_draft()
    }
}

#[rstest]
#[case::today_itself(DAY, &[Weekday::Monday], &[MON])]
#[case::next_monday(NEXT_MONDAY, &[Weekday::Monday], &[MON])]
#[case::last_monday(date(2026, 12, 7), &[Weekday::Monday], &[])]
#[case::sunday(SUNDAY, &[Weekday::Monday], &[])]
#[case::sunday_set(SUNDAY, &[Weekday::Sunday], &[SUN])]
#[case::nothing_set(DAY, &[], &[])]
fn a_draft_names_its_day_when_it_is_a_rest_day(#[case] day: Date, #[case] rest: &[Weekday], #[case] expected: &[&str]) {
    let lines = lines(&draft_on(day), None, Some(resting(rest)), BookingStatus::Confirmed);

    assert_eq!(lines, expected);
}

#[rstest]
#[case::ends_at_midnight((SUNDAY, 22), (SUNDAY, 24), &[Weekday::Monday], &[])]
#[case::over_midnight((SUNDAY, 22), (NEXT_MONDAY, 1), &[Weekday::Monday], &[MON])]
#[case::both_days_in_date_order((SUNDAY, 22), (NEXT_MONDAY, 1), &[Weekday::Monday, Weekday::Sunday], &[SUN, MON])]
#[case::from_last_sunday_into_today((LAST_SUNDAY, 22), (DAY, 1), &[Weekday::Monday, Weekday::Sunday], &[MON])]
#[case::ended_at_todays_midnight((LAST_SUNDAY, 22), (LAST_SUNDAY, 24), &[Weekday::Monday, Weekday::Sunday], &[])]
#[case::two_mondays_once((DAY, 1), (NEXT_MONDAY, 2), &[Weekday::Monday], &[MON])]
#[case::long_past_still_reaching_today((date(2026, 12, 1), 1), (DAY, 1), &[Weekday::Monday], &[MON])]
fn a_kept_time_counts_every_day_it_covers_part_of(
    #[case] from: (Date, u8),
    #[case] to: (Date, u8),
    #[case] rest: &[Weekday],
    #[case] expected: &[&str],
) {
    let draft = draft_on(from.0);

    let lines = lines(
        &draft,
        Some(kept(from, to)),
        Some(resting(rest)),
        BookingStatus::Confirmed,
    );

    assert_eq!(lines, expected);
}

#[rstest]
#[case::no_type(None)]
#[case::a_marker_type(Some(2))]
fn every_type_gets_the_hint(#[case] kind: Option<u128>) {
    let draft = EntryDraft {
        kind: kind.map(type_id),
        ..draft_on(DAY)
    };

    let lines = lines(
        &draft,
        None,
        Some(resting(&[Weekday::Monday])),
        BookingStatus::Confirmed,
    );

    assert_eq!(lines, [MON]);
}

#[rstest]
#[case::cancelled(BookingStatus::Cancelled, &[])]
#[case::requested(BookingStatus::Requested, &[MON])]
fn an_entry_of_a_cancelled_booking_has_no_hint(#[case] status: BookingStatus, #[case] expected: &[&str]) {
    let draft = EntryDraft {
        link: in_booking(5),
        ..draft_on(DAY)
    };

    let lines = lines(&draft, None, Some(resting(&[Weekday::Monday])), status);

    assert_eq!(lines, expected);
}

#[test]
fn there_is_no_hint_while_the_planning_is_unknown() {
    let lines = lines(&draft_on(DAY), None, None, BookingStatus::Confirmed);

    assert_eq!(lines, Vec::<String>::new());
}

#[test]
fn there_is_no_hint_while_the_end_is_before_the_start() {
    let draft = EntryDraft {
        end: quarter(11, 0),
        ..draft_on(DAY)
    };

    let lines = lines(
        &draft,
        None,
        Some(resting(&[Weekday::Monday])),
        BookingStatus::Confirmed,
    );

    assert_eq!(lines, Vec::<String>::new());
}

/// The sheet of a new entry from `draft` in `locale` with Monday a rest day.
fn rest_sheet(locale: &str, draft: EntryDraft) -> Harness<'static, Fixture> {
    let mut harness = new_sheet(locale, draft);
    harness.state_mut().planning = Some(resting(&[Weekday::Monday]));
    harness.run_steps(8);
    harness
}

#[rstest]
#[case::german("de", "Ruhetag", MON)]
#[case::english("en", "Rest day", "Monday is set as a rest day.")]
fn the_sheet_says_that_the_day_is_a_rest_day_and_still_saves(
    #[case] locale: &str,
    #[case] title: &str,
    #[case] line: &str,
) {
    let mut harness = rest_sheet(locale, new_draft());

    harness.get_by_role_and_label(Role::Label, title);
    harness.get_by_role_and_label(Role::Label, line);
    let save = if locale == "de" { "Speichern" } else { "Save" };
    let button = harness.get_by_role_and_label(Role::Button, save);
    assert!(!button.accesskit_node().is_disabled());
    click_button(&mut harness, save);
    assert_eq!(harness.state().sent.len(), 1, "{:?}", harness.state().sent);
}

#[test]
fn the_hint_goes_once_another_date_is_picked() {
    let mut harness = rest_sheet("de", new_draft());
    assert!(has_text(&harness, MON), "setup");

    point_at(&mut harness, Role::Button, "Datum, Montag, 14. Dezember 2026");
    point_at(&mut harness, Role::Button, "Dienstag, 15. Dezember 2026");

    assert!(!has_text(&harness, MON));
    assert!(!has_text(&harness, "Ruhetag"));
}

#[test]
fn the_hint_follows_the_booking_picked() {
    let draft = EntryDraft {
        link: in_booking(7),
        ..new_draft()
    };
    let mut harness = rest_sheet("de", draft);
    harness.state_mut().directory = Directory::of(customers(), bookings());
    harness.run_steps(8);
    assert!(!has_text(&harness, MON), "a cancelled booking");

    pick(&mut harness, "Buchung", ANNAS);

    harness.get_by_label(MON);
}

/// The sheet of a new entry of the type Event on a rest day, with an entry of the same studio and type at the same time,
/// so that all three boxes show.
fn all_three(size: egui::Vec2) -> Harness<'static, Fixture> {
    let draft = EntryDraft {
        kind: Some(type_id(1)),
        ..new_draft()
    };
    let mut harness = sheet_in(
        "de",
        size,
        |d| d.open_new_entry(draft),
        vec![staffed(10, 1, "12:30", "13:30", "Eins")],
    );
    let state = harness.state_mut();
    state.types[0].staffing = oh3_core::StaffingRole::Binds;
    state.planning = Some(resting(&[Weekday::Monday]));
    harness.run_steps(8);
    harness
}

#[test]
fn the_rest_day_box_is_above_the_overlap_and_the_staffing_box() {
    let harness = all_three(egui::vec2(800.0, 1400.0));

    let rest = harness.get_by_label("Ruhetag").rect();
    let overlap = harness.get_by_label("Überschneidet sich mit:").rect();
    let staffing = harness.get_by_label(STAFFING_TITLE).rect();

    assert!(rest.bottom() <= overlap.top(), "{rest:?} not above {overlap:?}");
    assert!(overlap.bottom() <= staffing.top(), "{overlap:?} not above {staffing:?}");
}

#[test]
fn three_boxes_leave_the_gap_round_the_sheet_whole_in_the_minimum_window() {
    let size = egui::vec2(800.0, 500.0);
    let harness = all_three(size);

    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();

    assert!(
        (heading.top() - (WINDOW_GAP + PADDING)).abs() <= 1.0,
        "{heading:?} is not at the sheet's top edge"
    );
    assert!(
        (save.bottom() - (size.y - WINDOW_GAP - PADDING)).abs() <= 1.0,
        "{save:?} is not at the sheet's bottom edge"
    );
}

/// The worker refuses the save the sheet just asked for.
fn fail_the_save(harness: &mut Harness<'static, Fixture>) {
    harness.run_steps(2);
    assert_eq!(harness.state().sent.len(), 1, "setup");
    let failure = Failure::new(FailureKind::Save, "database is locked");
    harness.state_mut().dialogs.saved(SaveId(1), Err(failure));
    harness.run_steps(8);
}

#[test]
fn three_boxes_and_a_failed_save_keep_the_heading_and_the_buttons_inside_the_minimum_window() {
    let size = egui::vec2(800.0, 500.0);
    let mut harness = all_three(size);
    click_button(&mut harness, "Speichern");
    fail_the_save(&mut harness);

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    assert!(window.contains_rect(heading), "{heading:?} outside {window:?}");
    for label in ["Speichern", "Abbrechen"] {
        let button = harness.get_by_role_and_label(Role::Button, label).rect();
        assert!(window.contains_rect(button), "{label} {button:?} outside {window:?}");
    }
}

#[test]
fn the_focused_note_is_in_view_after_a_failed_save_under_three_boxes() {
    let mut harness = all_three(egui::vec2(800.0, 500.0));
    harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").focus();
    harness.run_steps(8);
    // An accessibility click leaves the focus in the note.
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    fail_the_save(&mut harness);

    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").rect();
    // The fields' area ends above the first box: its title less the box's margin, its line and the space between them.
    let gap = f32::from(WARNING_MARGIN) + 1.0 + harness.ctx.global_style().spacing.item_spacing.y;
    let edge = harness.get_by_label("Ruhetag").rect().top() - gap;
    // Its four rows are whole: of the 8 empty points below them the area may cut the last two.
    assert!(
        note.top() >= heading.bottom() && note.bottom() <= edge + 2.5,
        "{note:?} outside {}..{edge}",
        heading.bottom()
    );
}

/// The sheet of a stored entry from Sunday 22:00 to Monday 01:00, both to come, with Monday a rest day.
fn over_midnight_sheet() -> Harness<'static, Fixture> {
    let stored = CalendarEntry {
        time: kept((SUNDAY, 22), (NEXT_MONDAY, 1)),
        ..titled(7, 1, "Shooting")
    };
    let mut harness = edit_sheet(&stored, Vec::new());
    harness.state_mut().planning = Some(resting(&[Weekday::Monday]));
    harness.run_steps(8);
    harness
}

#[rstest]
#[case::date("Datum, Sonntag, 20. Dezember 2026", "Dienstag, 22. Dezember 2026")]
#[case::end_time("Ende", "23:00")]
fn a_stored_entry_over_midnight_has_its_hint_until_its_time_is_changed(#[case] field: &str, #[case] value: &str) {
    let mut harness = over_midnight_sheet();
    harness.get_by_role_and_label(Role::Label, MON);

    if field == "Ende" {
        pick(&mut harness, field, value);
    } else {
        point_at(&mut harness, Role::Button, field);
        point_at(&mut harness, Role::Button, value);
    }

    assert!(!has_text(&harness, MON));
}
