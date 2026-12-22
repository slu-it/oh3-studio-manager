//! Rest days seen through the calendar: the grey of the day, week and month views, and the label "Ruhetag" (ADR 0028).

use super::*;
use crate::style::off_hours_fill;
use jiff::civil::Weekday;
use oh3_core::{Planning, RestDays};
use oh3_ui::style::DAY_EDGE;
use oh3_ui::test_support::filled_rects;
use rstest::rstest;

const EVERY_DAY: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// `fixture` with a studio that is closed on `days`.
fn resting(fixture: Fixture, days: &[Weekday]) -> Fixture {
    let rest_days = days.iter().fold(RestDays::NONE, |set, &day| set.with(day, true));
    Fixture {
        planning: Some(Planning {
            rest_days,
            ..Planning::default()
        }),
        ..fixture
    }
}

/// The rect of the header cell of the day or studio named `name`, whatever else its name says.
fn header(harness: &Harness<'static, Fixture>, name: &str) -> Rect {
    let named = harness.query_all_by_role(Role::Label).find(|node| {
        let label = node.accesskit_node().label().or_else(|| node.value());
        label.is_some_and(|label| label == name || label.starts_with(&format!("{name},")))
    });
    named.unwrap_or_else(|| panic!("no header {name}")).rect()
}

/// The shade painted, left to right and top to bottom.
fn shade(harness: &Harness<'static, Fixture>) -> Vec<Rect> {
    let fill = off_hours_fill(&harness.ctx.global_style().visuals);
    let mut rects = filled_rects(harness, fill);
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()).then(a.top().total_cmp(&b.top())));
    rects
}

/// What should be shaded in the column headed `name`: all of it, or the hours outside the core hours.
fn expected(harness: &Harness<'static, Fixture>, name: &str, rest: bool) -> Vec<Rect> {
    let header = header(harness, name);
    let y = |hour: f32| y_of(header, &harness.state().state, hour * 60.0);
    let band = |top: f32, bottom: f32| Rect::from_x_y_ranges(header.x_range(), top..=bottom);
    if rest {
        vec![band(y(0.0) - DAY_EDGE, y(24.0) + DAY_EDGE)]
    } else {
        vec![band(y(0.0) - DAY_EDGE, y(10.0)), band(y(22.0), y(24.0) + DAY_EDGE)]
    }
}

/// That exactly the columns `names` are shaded, those marked `true` over the whole day.
fn assert_shade(harness: &Harness<'static, Fixture>, names: &[(&str, bool)]) {
    let wanted: Vec<Rect> = names
        .iter()
        .flat_map(|&(name, rest)| expected(harness, name, rest))
        .collect();
    let found = shade(harness);
    let near = |a: &Rect, b: &Rect| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5;
    assert!(
        found.len() == wanted.len() && found.iter().zip(&wanted).all(|(a, b)| near(a, b)),
        "{found:?}\nexpected {wanted:?}"
    );
}

/// A window whose week columns hold a date and the label after it.
const WIDE: egui::Vec2 = vec2(1400.0, 700.0);

const WEEK: [&str; 7] = [
    "Mo 14.12.",
    "Di 15.12.",
    "Mi 16.12.",
    "Do 17.12.",
    "Fr 18.12.",
    "Sa 19.12.",
    "So 20.12.",
];

#[rstest]
#[case::monday(&[Weekday::Monday], &[true, false, false, false, false, false, false])]
#[case::sunday(&[Weekday::Sunday], &[false, false, false, false, false, false, true])]
#[case::every_day(&EVERY_DAY, &[true; 7])]
#[case::no_day(&[], &[false; 7])]
fn a_rest_day_is_shaded_over_its_whole_column_once(#[case] days: &[Weekday], #[case] rest: &[bool; 7]) {
    let harness = resting(Fixture::new(), days).harness("de");

    let wanted: Vec<(&str, bool)> = WEEK.into_iter().zip(*rest).collect();
    assert_shade(&harness, &wanted);
}

#[test]
fn nothing_is_shaded_as_a_rest_day_while_the_planning_is_unknown() {
    let harness = Fixture::new().harness("de");

    assert_shade(&harness, &WEEK.map(|day| (day, false)));
}

#[test]
fn next_week_is_shaded_and_last_week_is_not() {
    let mut harness = resting(Fixture::new(), &[Weekday::Monday]).harness("de");
    click(&mut harness, "Weiter");
    assert_shade(
        &harness,
        &[
            ("Mo 21.12.", true),
            ("Di 22.12.", false),
            ("Mi 23.12.", false),
            ("Do 24.12.", false),
            ("Fr 25.12.", false),
            ("Sa 26.12.", false),
            ("So 27.12.", false),
        ],
    );

    click(&mut harness, "Zurück");
    click(&mut harness, "Zurück");
    assert_shade(
        &harness,
        &[
            ("Mo 7.12.", false),
            ("Di 8.12.", false),
            ("Mi 9.12.", false),
            ("Do 10.12.", false),
            ("Fr 11.12.", false),
            ("Sa 12.12.", false),
            ("So 13.12.", false),
        ],
    );
}

#[rstest]
#[case::all_studios(Scope::Combined, &["A", "B"])]
#[case::one_studio(Scope::Studio(id(1)), &["Mo 14.12."])]
#[case::a_bookings_day(Scope::Booking(oh3_ui::test_support::booking_id(5)), &["A", "B"])]
fn every_column_of_a_rest_day_is_shaded_in_the_day_view(#[case] scope: Scope, #[case] columns: &[&str]) {
    let harness = resting(Fixture::new().mode(CalendarMode::Day).scope(scope), &[Weekday::Monday]).harness("de");

    let wanted: Vec<(&str, bool)> = columns.iter().map(|&name| (name, true)).collect();
    assert_shade(&harness, &wanted);
}

/// The rect of the month cell of `day` (German), whatever else its name says.
fn cell(harness: &Harness<'static, Fixture>, day: &str) -> Rect {
    let named = harness.query_all_by_role(Role::Button).find(|node| {
        let label = node.accesskit_node().label();
        label.is_some_and(|label| label.starts_with(&format!("{day},")))
    });
    named.unwrap_or_else(|| panic!("no cell {day}")).rect()
}

#[rstest]
// The grid of December 2026 ends in January: its Monday is shaded like the others. The 7th is past.
#[case::monday(&[Weekday::Monday], &[
    "Montag, 14. Dezember 2026",
    "Montag, 21. Dezember 2026",
    "Montag, 28. Dezember 2026",
    "Montag, 4. Januar 2027",
])]
#[case::no_day(&[], &[])]
fn a_rest_days_month_cell_is_shaded_also_in_the_neighbouring_month(#[case] days: &[Weekday], #[case] shaded: &[&str]) {
    let harness = resting(Fixture::new().mode(CalendarMode::Month), days).harness("de");

    let wanted: Vec<Rect> = shaded.iter().map(|day| cell(&harness, day)).collect();
    let mut found = shade(&harness);
    found.sort_by(|a, b| a.top().total_cmp(&b.top()));
    assert!(
        found.len() == wanted.len()
            && found
                .iter()
                .zip(&wanted)
                .all(|(a, b)| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5),
        "{found:?}\nexpected {wanted:?}"
    );
}

/// The name screen readers get for the header cell of the day `name`.
fn header_name(harness: &Harness<'static, Fixture>, name: &str) -> String {
    let rect = header(harness, name);
    let found = harness.query_all_by_role(Role::Label).find(|node| node.rect() == rect);
    let node = found.unwrap_or_else(|| panic!("no header {name}"));
    node.accesskit_node()
        .label()
        .or_else(|| node.value())
        .unwrap_or_default()
}

#[rstest]
#[case::german_week("de", Scope::Combined, CalendarMode::Week, "Mo 14.12.", "Ruhetag")]
#[case::english_week("en", Scope::Combined, CalendarMode::Week, "Mon 14 Dec", "Rest day")]
#[case::a_studios_week("de", Scope::Studio(id(1)), CalendarMode::Week, "Mo 14.12.", "Ruhetag")]
#[case::a_studios_day("de", Scope::Studio(id(1)), CalendarMode::Day, "Mo 14.12.", "Ruhetag")]
fn a_rest_days_header_says_so_after_its_date(
    #[case] locale: &str,
    #[case] scope: Scope,
    #[case] mode: CalendarMode,
    #[case] day: &str,
    #[case] word: &str,
) {
    let harness = resting(Fixture::new().scope(scope).mode(mode), &[Weekday::Monday]).harness_sized(locale, WIDE);

    let (date, ..) = painted_one(&harness, day);
    let (label, color, _) = painted_one(&harness, word);
    assert!(
        (label.left() - (date.right() + crate::grid::TEXT_GAP)).abs() < 0.5,
        "{label:?} after {date:?}"
    );
    assert!(
        (label.center().y - date.center().y).abs() < 0.5,
        "{label:?} beside {date:?}"
    );
    assert!(label.height() < date.height(), "small text: {label:?}");
    assert_eq!(color, harness.ctx.global_style().visuals.weak_text_color());
    assert_eq!(header_name(&harness, day), format!("{day}, {word}"));
}

#[test]
fn another_day_says_nothing_of_rest_days() {
    let harness = resting(Fixture::new(), &[Weekday::Monday]).harness_sized("de", WIDE);

    assert_eq!(header_name(&harness, "Di 15.12."), "Di 15.12.");
    assert_eq!(painted(&harness, "Ruhetag").len(), 1);
}

#[test]
fn a_header_too_narrow_keeps_its_date_and_only_screen_readers_are_told() {
    let size = vec2(800.0, 700.0);
    let harness = resting(Fixture::new(), &[Weekday::Monday]).harness_sized("de", size);
    let without = Fixture::new().harness_sized("de", size);

    assert_eq!(painted(&harness, "Ruhetag"), []);
    assert_eq!(
        painted_one(&harness, "Mo 14.12.").0,
        painted_one(&without, "Mo 14.12.").0
    );
    assert_eq!(elided(&harness, "Mo 14.12."), [false]);
    assert_eq!(header_name(&harness, "Mo 14.12."), "Mo 14.12., Ruhetag");
}

#[test]
fn the_studios_headers_of_the_day_view_carry_no_label() {
    let harness = resting(Fixture::new().mode(CalendarMode::Day), &[Weekday::Monday]).harness("de");

    assert_eq!(painted(&harness, "Ruhetag"), []);
    assert_eq!(header_name(&harness, "A"), "A");
    assert_eq!(header_name(&harness, "B"), "B");
}

fn month() -> Fixture {
    Fixture::new().mode(CalendarMode::Month)
}

/// The labels painted as `word`, top to bottom.
fn labels(harness: &Harness<'static, Fixture>, word: &str) -> Vec<(Rect, Color32)> {
    let mut found: Vec<_> = painted(harness, word)
        .into_iter()
        .map(|(rect, color, _)| (rect, color))
        .collect();
    found.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    found
}

#[rstest]
#[case::german("de", "Ruhetag", "Montag, 28. Dezember 2026, keine Einträge")]
#[case::english("en", "Rest day", "Monday 28 December 2026, no entries")]
fn a_rest_days_cell_says_so_right_of_its_number(#[case] locale: &str, #[case] word: &str, #[case] name: &str) {
    let harness = resting(month(), &[Weekday::Monday]).harness(locale);

    let found = labels(&harness, word);
    assert_eq!(found.len(), 4, "14, 21 and 28 December and 4 January: {found:?}");
    let cell = rect_of(&harness, Role::Button, &format!("{name}, {word}"));
    let (number, ..) = painted_one(&harness, "28");
    let (label, color) = found[2];
    assert!(
        (label.right() - (cell.right() - 4.0)).abs() < 0.5,
        "{label:?} in {cell:?}"
    );
    assert!(
        (label.center().y - number.center().y).abs() < 0.5,
        "{label:?} beside {number:?}"
    );
    assert!(label.height() < number.height(), "small text: {label:?}");
    assert_eq!(color, harness.ctx.global_style().visuals.weak_text_color());
}

#[test]
fn another_days_cell_says_nothing_of_rest_days() {
    let harness = resting(month(), &[Weekday::Monday]).harness("de");

    harness.get_by_role_and_label(Role::Button, "Dienstag, 29. Dezember 2026, keine Einträge");
    harness.get_by_role_and_label(Role::Button, "Montag, 7. Dezember 2026, keine Einträge");
}

/// Two entries on 28 December.
fn crowded() -> Fixture {
    let day = date(2026, 12, 28);
    month().entries(vec![
        entry(1, 1, day, "10:00", "11:00", "Eins", None),
        entry(2, 1, day, "12:00", "13:00", "Zwei", None),
    ])
}

#[rstest]
// Cells too short for a chip line: "+2" stands in the number row.
#[case::plus_n_beside_the_number(vec2(1000.0, 360.0), 3)]
// Cells with room for chip lines: the number row is free.
#[case::plus_n_below(vec2(1000.0, 700.0), 4)]
fn the_label_gives_way_to_plus_n_in_the_number_row(#[case] size: egui::Vec2, #[case] count: usize) {
    let harness = resting(crowded(), &[Weekday::Monday]).harness_sized("de", size);

    assert_eq!(labels(&harness, "Ruhetag").len(), count);
    rect_of(&harness, Role::Button, "Montag, 28. Dezember 2026, 2 Einträge, Ruhetag");
}

#[test]
fn a_cell_too_narrow_has_no_label_and_only_screen_readers_are_told() {
    let harness = resting(month(), &[Weekday::Monday]).harness_sized("de", vec2(500.0, 700.0));

    assert_eq!(labels(&harness, "Ruhetag"), []);
    rect_of(
        &harness,
        Role::Button,
        "Montag, 28. Dezember 2026, keine Einträge, Ruhetag",
    );
}

/// The day view of all studios, with Monday (today) as a rest day.
fn combined_day() -> Fixture {
    resting(Fixture::new().mode(CalendarMode::Day), &[Weekday::Monday])
}

#[rstest]
#[case::german("de", "Montag, 14. Dezember 2026", "Montag, 14. Dezember 2026 · Ruhetag")]
#[case::english("en", "Monday 14 December 2026", "Monday 14 December 2026 · Rest day")]
fn the_toolbars_date_says_a_rest_day_in_the_day_view_of_all_studios(
    #[case] locale: &str,
    #[case] date: &str,
    #[case] long: &str,
) {
    let harness = combined_day().harness_sized(locale, WIDE);

    painted_one(&harness, long);
    assert_eq!(painted(&harness, date), []);
    harness.get_by_role_and_label(Role::Button, long);
}

/// Every button of the toolbar, in the given language.
fn buttons(harness: &Harness<'static, Fixture>, locale: &str) -> Vec<Rect> {
    let names = if locale == "de" {
        TOOLBAR
    } else {
        [
            "Today",
            "Previous",
            "Next",
            "Day",
            "Week",
            "Month",
            "Zoom out",
            "Zoom in",
            "New entry",
        ]
    };
    names.map(|name| rect_of(harness, Role::Button, name)).into()
}

#[rstest]
#[case::german("de", "Montag, 14. Dezember 2026", "Montag, 14. Dezember 2026 · Ruhetag")]
#[case::english("en", "Monday 14 December 2026", "Monday 14 December 2026 · Rest day")]
fn a_rest_day_moves_no_button_and_no_row_at_any_width(#[case] locale: &str, #[case] date: &str, #[case] long: &str) {
    let (mut cut_in_one_row, mut whole_in_one_row, mut two_rows) = (0, 0, 0);
    for width in (700..=1100u16).step_by(10) {
        let size = vec2(f32::from(width), 700.0);
        let other = Fixture::new().mode(CalendarMode::Day).harness_sized(locale, size);
        let rest = combined_day().harness_sized(locale, size);

        assert_eq!(buttons(&rest, locale), buttons(&other, locale), "width {width}");
        let name = rest.get_by_role_and_label(Role::Button, long).rect();
        assert!(
            (name.center().y - other.get_by_role_and_label(Role::Button, date).rect().center().y).abs() < 0.5,
            "width {width}: another row"
        );
        let buttons = buttons(&rest, locale);
        let one_row = (name.center().y - buttons[0].center().y).abs() < 1.0;
        let whole = !painted(&rest, long).is_empty();
        let shown = painted_one(&rest, if whole { long } else { date }).0;
        if one_row {
            // Month is the last button of the left group, Zoom out the first of the right one.
            assert!(
                shown.left() >= buttons[5].right() && shown.right() <= buttons[6].left(),
                "width {width}: {shown:?} over a button"
            );
            if whole {
                whole_in_one_row += 1;
            } else {
                cut_in_one_row += 1;
            }
        } else {
            assert!(whole, "width {width}: the whole row holds the text");
            two_rows += 1;
        }
    }
    assert!(
        cut_in_one_row > 0 && whole_in_one_row > 0 && two_rows > 0,
        "{cut_in_one_row} {whole_in_one_row} {two_rows}"
    );
}

#[test]
fn a_rest_day_does_not_widen_the_page_where_the_date_has_a_row_of_its_own() {
    // One studio: its column is as wide as the page less the time axis.
    let one = |fixture: Fixture| fixture.studios(vec![coloured(1, "A", StudioColor::Blue)]);
    for width in 290..=330u16 {
        let size = vec2(f32::from(width), 700.0);
        let other = one(Fixture::new().mode(CalendarMode::Day)).harness_sized("de", size);
        let rest = one(combined_day()).harness_sized("de", size);

        assert_eq!(header(&rest, "A").width(), header(&other, "A").width(), "width {width}");
    }
}

#[rstest]
#[case::german("de", "Montag, 14. Dezember 2026", "Montag, 14. Dezember 2026 · Ruhetag", "Ruhetag")]
#[case::english("en", "Monday 14 December 2026", "Monday 14 December 2026 · Rest day", "Rest day")]
fn a_date_without_room_for_the_word_has_it_as_hover_text(
    #[case] locale: &str,
    #[case] date: &str,
    #[case] long: &str,
    #[case] word: &str,
) {
    // The widest window of the sweep that shows the date alone in one row.
    let mut harness = (700..=1100u16)
        .rev()
        .step_by(2)
        .map(|width| combined_day().harness_sized(locale, vec2(f32::from(width), 700.0)))
        .find(|harness| !painted(harness, date).is_empty())
        .expect("a width without room");
    assert_eq!(painted(&harness, word), [], "no hover yet");
    let node = harness.get_by_role_and_label(Role::Button, long);
    // The name says it: a description would have a screen reader say it twice.
    assert_eq!(node.accesskit_node().description(), None);

    let button = node.rect();
    harness.hover_at(button.center());
    for _ in 0..8 {
        harness.step();
    }

    painted_one(&harness, word);
}

#[test]
fn a_date_with_the_word_has_no_hover_text() {
    let mut harness = combined_day().harness_sized("de", WIDE);

    let button = harness
        .get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026 · Ruhetag")
        .rect();
    harness.hover_at(button.center());
    for _ in 0..8 {
        harness.step();
    }

    assert_eq!(painted(&harness, "Ruhetag"), []);
}

#[rstest]
#[case::week(Scope::Combined, CalendarMode::Week, "KW 51 · 14.–20. Dez. 2026")]
#[case::month(Scope::Combined, CalendarMode::Month, "Dezember 2026")]
#[case::a_studios_day(Scope::Studio(id(1)), CalendarMode::Day, "Montag, 14. Dezember 2026")]
fn the_toolbar_says_nothing_where_a_header_or_a_cell_does(
    #[case] scope: Scope,
    #[case] mode: CalendarMode,
    #[case] label: &str,
) {
    let harness = resting(Fixture::new().scope(scope).mode(mode), &EVERY_DAY).harness_sized("de", WIDE);

    harness.get_by_role_and_label(Role::Button, label);
    painted_one(&harness, label);
}

#[test]
fn the_toolbar_says_nothing_of_a_past_day() {
    let mut harness = combined_day().harness_sized("de", WIDE);

    for _ in 0..7 {
        click(&mut harness, "Zurück");
    }

    harness.get_by_role_and_label(Role::Button, "Montag, 7. Dezember 2026");
}

const CANCELLED: &str = "Storniert: Die Einträge stehen nicht im Kalender.";

/// The page of the booking 5 on today, which has `status`, with `rest` as the rest days.
fn booking_page(status: oh3_core::BookingStatus, rest: &[Weekday]) -> Fixture {
    let fixture = Fixture {
        directory: Directory::of(
            vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
            vec![oh3_ui::test_support::booked(5, 1, TODAY, status, "", "")],
        ),
        ..Fixture::new().of_booking(5)
    };
    resting(fixture, rest)
}

#[rstest]
#[case::a_rest_day(oh3_core::BookingStatus::Confirmed, &[Weekday::Monday], Some("Ruhetag".to_owned()))]
#[case::cancelled_first(
    oh3_core::BookingStatus::Cancelled,
    &[Weekday::Monday],
    Some(format!("{CANCELLED} · Ruhetag"))
)]
#[case::another_day(oh3_core::BookingStatus::Confirmed, &[Weekday::Tuesday], None)]
#[case::cancelled_on_another_day(oh3_core::BookingStatus::Cancelled, &[], Some(CANCELLED.to_owned()))]
fn a_bookings_page_says_a_rest_day_in_the_note_above_the_day(
    #[case] status: oh3_core::BookingStatus,
    #[case] days: &[Weekday],
    #[case] note: Option<String>,
) {
    let harness = booking_page(status, days).harness("de");

    let found: Vec<String> = harness
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.accesskit_node().label().or_else(|| node.value()))
        .filter(|text| text.contains("Ruhetag") || text.contains("Storniert"))
        .collect();
    assert_eq!(found, note.clone().into_iter().collect::<Vec<_>>());
    if let Some(note) = note {
        painted_one(&harness, &note);
    }
}

#[test]
fn a_click_on_a_rest_day_starts_an_entry_at_its_slot() {
    let mut harness = resting(Fixture::new(), &[Weekday::Monday]).harness("de");
    let column = header(&harness, "Mo 14.12.");

    let at = pos2(
        column.center().x,
        y_of(column, &harness.state().state, 13.0 * 60.0 + 5.0),
    );
    click_at(&mut harness, at);

    assert_eq!(
        harness.state().actions,
        [CalendarAction::NewAt {
            studio: None,
            date: TODAY,
            start: oh3_ui::test_support::quarter("13:00")
        }]
    );
}

#[test]
fn an_entry_dragged_onto_a_rest_day_is_dropped_there() {
    let day = date(2026, 12, 15);
    let entry = entry(7, 1, day, "10:00", "12:00", "Shooting", None);
    let id = entry.id;
    let mut harness = resting(Fixture::new().entries(vec![entry]), &[Weekday::Monday]).harness("de");
    let at = |column: &str| {
        let column = header(&harness, column);
        pos2(column.center().x, y_of(column, &harness.state().state, 11.0 * 60.0))
    };
    let (from, to) = (at("Di 15.12."), at("Mo 14.12."));

    oh3_ui::test_support::drag(&mut harness, from, to);

    assert_eq!(
        harness.state().actions,
        [CalendarAction::Reschedule {
            id,
            time: range(TODAY, "10:00", "12:00")
        }]
    );
}
