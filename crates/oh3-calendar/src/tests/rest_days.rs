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
