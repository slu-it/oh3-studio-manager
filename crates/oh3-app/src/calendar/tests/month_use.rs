//! The month view in use: a click on a cell, a chip or "+N", a studio's page, zoom and scrolling.

use super::month::{crowded, empty_cell, month};
use super::*;
use crate::calendar::month::{self, Fit};

#[test]
fn clicking_an_empty_cell_opens_that_day_scrolled_to_nine() {
    let mut harness = month().harness("de");

    click(&mut harness, &empty_cell("Dienstag, 15. Dezember 2026"));

    harness.get_by_label("Dienstag, 15. Dezember 2026");
    let state = &harness.state().state;
    assert_eq!(
        (state.mode(), state.view.anchor),
        (CalendarMode::Day, date(2026, 12, 15))
    );
    assert_eq!(
        harness.state().output.unwrap().range,
        oh3_core::day_range(date(2026, 12, 15))
    );
    assert!(
        (state.offset() - 9.0 * state.hour_height()).abs() < 0.5,
        "{}",
        state.offset()
    );
    assert_eq!(harness.state().actions, []);
}

#[test]
fn clicking_the_free_area_of_a_cell_with_chips_opens_the_day_and_no_booking() {
    let mut harness = month()
        .bookings(vec![booking(1, 1, date(2026, 12, 16), "10:00", "11:00", "One", None)])
        .harness("de");
    let cell = rect_of(&harness, Role::Button, "Mittwoch, 16. Dezember 2026, 1 Termin");

    click_at(&mut harness, cell.left_bottom() + vec2(10.0, -6.0));

    assert_eq!(harness.state().state.view.anchor, date(2026, 12, 16));
    assert_eq!(harness.state().state.mode(), CalendarMode::Day);
    assert_eq!(harness.state().actions, []);
}

#[test]
fn clicking_the_plus_n_line_opens_that_day() {
    let mut harness = crowded().harness("de");
    let Fit { more, .. } = month::fit(
        5,
        rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Termine").height(),
    );

    click(&mut harness, &format!("+{more} weitere"));

    assert_eq!(harness.state().state.mode(), CalendarMode::Day);
    assert_eq!(harness.state().state.view.anchor, TODAY);
    assert_eq!(harness.state().actions, []);
}

#[test]
fn clicking_a_chip_opens_its_booking_and_stays_in_the_month() {
    let mut harness = month()
        .bookings(vec![booking(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");

    click(&mut harness, "10:00–12:00, Shooting, A");

    assert_eq!(
        harness.state().actions,
        [CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(7)))]
    );
    assert_eq!(harness.state().state.mode(), CalendarMode::Month);
}

#[test]
fn a_studio_page_shows_only_its_studios_chips() {
    let harness = month()
        .scope(Scope::Studio(id(2)))
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "11:00", "Of A", None),
            booking(2, 2, TODAY, "10:00", "11:00", "Of B", None),
            booking(3, 9, TODAY, "10:00", "11:00", "Gone", None),
        ])
        .harness("de");

    harness.get_by_role_and_label(Role::Button, "10:00–11:00, Of B, B");
    assert!(harness.query_by_label_contains("Of A").is_none());
    assert!(harness.query_by_label_contains("Gone").is_none());
    harness.get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026, 1 Termin");
}

#[test]
fn month_zoom_in_gives_the_rows_more_height_and_stops_at_two_weeks() {
    let mut harness = month().harness("de");
    let height = |harness: &Harness<'static, Fixture>| {
        rect_of(harness, Role::Button, &empty_cell("Montag, 30. November 2026")).height()
    };
    let six = height(&harness);

    click(&mut harness, "Vergrößern");

    assert_eq!(harness.state().state.weeks().weeks(), 5);
    assert!(
        (height(&harness) - six * 6.0 / 5.0).abs() < 0.5,
        "{} {six}",
        height(&harness)
    );
    for _ in 0..5 {
        click(&mut harness, "Vergrößern");
    }
    assert_eq!(harness.state().state.weeks().weeks(), 2);
    assert!((height(&harness) - six * 3.0).abs() < 0.5);
    click(&mut harness, "Verkleinern");
    assert_eq!(harness.state().state.weeks().weeks(), 3);
    assert_eq!(
        harness.state().state.span(),
        HourSpan::default(),
        "the hour zoom is untouched"
    );
}

#[test]
fn month_zoom_out_stops_at_six_weeks_and_leaves_the_hour_span() {
    let mut harness = month().harness("de");

    click(&mut harness, "Verkleinern");

    assert_eq!(harness.state().state.weeks(), MonthWeeks::default());
    assert_eq!(harness.state().state.span(), HourSpan::default());
}

#[test]
fn zoomed_in_the_month_scrolls_vertically() {
    let mut harness = month().weeks(2).harness("de");
    let last = rect_of(&harness, Role::Button, &empty_cell("Sonntag, 10. Januar 2027"));
    let first = rect_of(&harness, Role::Button, &empty_cell("Montag, 30. November 2026"));
    assert!(last.top() > SIZE.y, "{last:?} is below the window");

    wheel(&mut harness, first.center(), 2000.0);

    let last = rect_of(&harness, Role::Button, &empty_cell("Sonntag, 10. Januar 2027"));
    assert!(last.bottom() <= SIZE.y + 1.0, "{last:?}");
}

/// Presses and releases the primary button at `pos`.
fn click_at(harness: &mut Harness<'static, Fixture>, pos: Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

#[test]
fn another_month_shows_from_its_top_again() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).weeks(2).harness("de");
    let top = rect_of(&harness, Role::Button, "Montag, 30. November 2026, keine Termine").top();
    let later = "Montag, 14. Dezember 2026, keine Termine";
    let unscrolled = rect_of(&harness, Role::Button, later).top();
    wheel(&mut harness, pos2(500.0, 400.0), 100.0);
    assert!(rect_of(&harness, Role::Button, later).top() < unscrolled - 50.0);

    click(&mut harness, "Weiter");

    // January 2027's grid begins on Monday 28 December.
    let first = rect_of(&harness, Role::Button, "Montag, 28. Dezember 2026, keine Termine");
    assert_eq!(first.top(), top);
}

#[test]
fn a_month_pinch_that_leaves_the_body_starts_over_when_it_returns() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let inside = pos2(500.0, 400.0);
    let toolbar = rect_of(&harness, Role::Button, "Heute").center();
    harness.hover_at(inside);
    harness.run();

    // Events pushed straight into the input make each step one frame, with no frame without zoom in between. 1.2 and
    // 1.1 make a step (1.25) only when the stretch over the toolbar does not break them.
    harness.input_mut().events.push(egui::Event::Zoom(1.2));
    harness.step();
    harness.input_mut().events.push(egui::Event::PointerMoved(toolbar));
    harness.step();
    harness.input_mut().events.push(egui::Event::PointerMoved(inside));
    harness.input_mut().events.push(egui::Event::Zoom(1.1));
    harness.step();

    assert_eq!(harness.state().state.weeks(), MonthWeeks::default());
}
