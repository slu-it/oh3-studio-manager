//! Go to a date: the toolbar's range label opens the month picker in a popup; a pick shows that date in the same mode.

use super::*;

const RANGE_WEEK: &str = "KW 51 · 14.–20. Dez. 2026";

/// Whether the picker's day button for `label` is on screen.
fn picker_shows(harness: &Harness<'static, Fixture>, label: &str) -> bool {
    harness.query_by_role_and_label(Role::Button, label).is_some()
}

#[test]
fn the_range_label_is_a_button_that_opens_the_month_picker_below_it() {
    let mut harness = Fixture::new().harness("de");
    assert!(
        !picker_shows(&harness, "Montag, 14. Dezember 2026"),
        "open before the click"
    );

    click(&mut harness, RANGE_WEEK);

    assert!(
        picker_shows(&harness, "Montag, 14. Dezember 2026"),
        "closed after the click"
    );
    let label = rect_of(&harness, Role::Button, RANGE_WEEK);
    let first_day = rect_of(&harness, Role::Button, "Montag, 30. November 2026");
    assert!(first_day.top() > label.bottom(), "{first_day:?} not below {label:?}");
}

#[rstest::rstest]
#[case::day(CalendarMode::Day, "Montag, 14. Dezember 2026")]
#[case::week(CalendarMode::Week, RANGE_WEEK)]
#[case::month(CalendarMode::Month, "Dezember 2026")]
fn picking_a_date_shows_it_in_the_same_mode_and_closes_the_picker(#[case] mode: CalendarMode, #[case] label: &str) {
    let mut harness = Fixture::new().mode(mode).harness("de");
    click(&mut harness, label);

    click(&mut harness, "Donnerstag, 31. Dezember 2026");

    let state = &harness.state().state;
    assert_eq!((state.mode(), state.view.anchor), (mode, date(2026, 12, 31)));
    assert!(!picker_shows(&harness, "Mittwoch, 30. Dezember 2026"), "still open");
}

#[test]
fn the_arrows_in_the_picker_browse_without_moving_the_calendar_or_closing_it() {
    let mut harness = Fixture::new().harness("de");
    click(&mut harness, RANGE_WEEK);

    click(&mut harness, "Nächster Monat");

    assert!(
        picker_shows(&harness, "Dienstag, 12. Januar 2027"),
        "not browsed or closed"
    );
    assert_eq!(harness.state().state.view.anchor, TODAY);
}

#[test]
fn escape_closes_the_picker_and_navigates_nowhere() {
    let mut harness = Fixture::new().harness("de");
    click(&mut harness, RANGE_WEEK);

    harness.key_press(egui::Key::Escape);
    harness.run();

    assert!(!picker_shows(&harness, "Montag, 14. Dezember 2026"), "still open");
    assert_eq!(harness.state().state.view.anchor, TODAY);
    assert_eq!(harness.state().actions, []);
}

/// Where a click outside the picker lands.
#[derive(Debug, Clone, Copy)]
enum Under {
    EmptySlot,
    Block,
    Chip,
    MonthDay,
}

#[rstest::rstest]
#[case::empty_slot(CalendarMode::Week, RANGE_WEEK, Under::EmptySlot)]
#[case::block(CalendarMode::Week, RANGE_WEEK, Under::Block)]
#[case::chip(CalendarMode::Month, "Dezember 2026", Under::Chip)]
#[case::month_day(CalendarMode::Month, "Dezember 2026", Under::MonthDay)]
fn a_click_outside_the_picker_only_closes_it_whatever_is_under_the_pointer(
    #[case] mode: CalendarMode,
    #[case] range: &str,
    #[case] under: Under,
) {
    let mut fixture = Fixture::new().mode(mode);
    // On Wednesday of the last week: below the picker in the Month view.
    fixture.bookings = vec![
        booking(1, 1, date(2026, 12, 20), "17:00", "18:00", "Shooting", None),
        booking(2, 1, date(2026, 12, 30), "14:00", "16:00", "Later", None),
    ];
    let mut harness = fixture.harness("de");
    click(&mut harness, range);
    let pos = match under {
        Under::EmptySlot => {
            // A column right of the picker, which hangs below the label in the middle of the toolbar.
            let column = rect_of(&harness, Role::Label, "Sa 19.12.");
            pos2(
                column.center().x,
                super::grid::y_of(column, &harness.state().state, 15.0 * 60.0),
            )
        }
        Under::Block => rect_of(&harness, Role::Button, "Shooting, 17:00–18:00, A").center(),
        Under::Chip => rect_of(&harness, Role::Button, "Later, 14:00–16:00, A").center(),
        Under::MonthDay => {
            let cell = rect_of(&harness, Role::Button, "Mittwoch, 30. Dezember 2026, 1 Termin");
            cell.left_bottom() + vec2(10.0, -6.0)
        }
    };

    click_at(&mut harness, pos);
    harness.run();

    assert!(!picker_shows(&harness, "Montag, 14. Dezember 2026"), "still open");
    let view = harness.state().state.view;
    assert_eq!((view.mode, view.anchor), (mode, TODAY));
    assert_eq!(harness.state().actions, []);
}

#[test]
fn opening_again_starts_at_the_shown_month_not_where_the_arrows_left_it() {
    let mut harness = Fixture::new().harness("de");
    click(&mut harness, RANGE_WEEK);
    click(&mut harness, "Nächster Monat");
    click(&mut harness, "Nächster Monat");
    harness.key_press(egui::Key::Escape);
    harness.run();

    click(&mut harness, RANGE_WEEK);

    assert!(picker_shows(&harness, "Montag, 14. Dezember 2026"), "not at December");
}

#[test]
fn no_shortcut_acts_while_the_picker_is_open() {
    let mut harness = Fixture::new().harness("de");
    click(&mut harness, RANGE_WEEK);

    harness.key_press(egui::Key::D);
    harness.run();

    assert_eq!(harness.state().state.mode(), CalendarMode::Week);
}
