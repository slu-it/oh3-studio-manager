//! The toolbar: its buttons as touch targets in one row, in every mode, and wrapping when narrow.

use super::*;

/// The toolbar's buttons in German, in their order.
pub(super) const TOOLBAR: [&str; 9] = [
    "Heute",
    "Zurück",
    "Weiter",
    "Tag",
    "Woche",
    "Monat",
    "Verkleinern",
    "Vergrößern",
    "Neuer Termin",
];

/// The toolbar's buttons in English, in their order.
const TOOLBAR_EN: [&str; 9] = [
    "Today",
    "Previous",
    "Next",
    "Day",
    "Week",
    "Month",
    "Zoom out",
    "Zoom in",
    "New booking",
];

#[test]
fn the_toolbar_shows_its_buttons_as_touch_targets_in_one_row_and_the_range() {
    let harness = Fixture::new().harness("de");

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();

    for (label, rect) in TOOLBAR.iter().zip(&rects) {
        assert!(rect.width() >= 44.0 && rect.height() >= 44.0, "{label}: {rect:?}");
        assert!(
            (rect.center().y - rects[0].center().y).abs() < 1.0,
            "{label} not in the row: {rect:?}"
        );
    }
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?}");
    }
    assert!(
        rects[2].right() < range.left() && range.right() < rects[3].left(),
        "{range:?}"
    );
    // Back and forward sit closer together than the other controls, as a pair.
    assert!(
        (rects[2].left() - rects[1].right() - toolbar::ARROW_GAP).abs() < 0.5,
        "{rects:?}"
    );
    // New booking sits at the right end.
    assert!(SIZE.x - rects[8].right() < 20.0, "{:?}", rects[8]);
}

/// Width of the content area in the window's default size: 1200 less the sidebar and the page's margins, plus the 8-pt
/// margin of the test harness on each side.
const DEFAULT_CONTENT: f32 = 1200.0 - crate::style::SIDEBAR_WIDTH - 48.0 + 16.0;

// The longest labels of each mode: the longest weekday in the longest month on a two-digit day; the week across the
// year end; the German week between two long short-month names (Sept.); the longest month name.
#[rstest::rstest]
#[case::german_day("de", CalendarMode::Day, date(2027, 9, 30))]
#[case::english_day("en", CalendarMode::Day, date(2027, 9, 29))]
#[case::german_week_across_the_year("de", CalendarMode::Week, date(2026, 12, 28))]
#[case::english_week_across_the_year("en", CalendarMode::Week, date(2026, 12, 28))]
#[case::german_week_between_sept_and_okt("de", CalendarMode::Week, date(2027, 9, 27))]
#[case::german_month("de", CalendarMode::Month, date(2027, 9, 29))]
#[case::english_month("en", CalendarMode::Month, date(2027, 9, 29))]
fn the_toolbar_fits_one_row_in_the_default_window_with_the_longest_label(
    #[case] locale: &str,
    #[case] mode: CalendarMode,
    #[case] day: Date,
) {
    rust_i18n::set_locale(locale);
    let mut fixture = Fixture::new();
    fixture.state = State::new(mode, HourSpan::default(), MonthWeeks::default(), day);
    let label = format::range_label(CalendarView::new(mode, day));
    let mut harness = Harness::builder()
        .with_size(vec2(DEFAULT_CONTENT, 700.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    booking_types: &fixture.types,
                    bookings: &fixture.bookings,
                    hidden: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            fixture,
        );
    harness.run();
    harness.get_by_label(&label);

    let buttons = if locale == "de" { TOOLBAR } else { TOOLBAR_EN };
    let rows: Vec<f32> = buttons
        .map(|button| rect_of(&harness, Role::Button, button).center().y)
        .into();

    assert!(rows.iter().all(|y| (y - rows[0]).abs() < 1.0), "{label}: {rows:?}");
    for mode_label in if locale == "de" {
        ["Tag", "Woche", "Monat"]
    } else {
        ["Day", "Week", "Month"]
    } {
        assert_eq!(
            elided(&harness, mode_label),
            [false],
            "the mode's label {mode_label} is cut"
        );
    }
}

#[test]
fn the_toolbar_wraps_when_narrow_and_keeps_every_button() {
    rust_i18n::set_locale("de");
    let mut harness = Harness::builder()
        .with_size(vec2(500.0, 700.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    booking_types: &fixture.types,
                    bookings: &fixture.bookings,
                    hidden: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            Fixture::new(),
        );
    harness.run();

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();

    for rect in &rects {
        assert!(rect.right() <= 500.0, "{rect:?}");
    }
    assert!(rects[6].top() > rects[0].bottom(), "no second row: {rects:?}");
}
