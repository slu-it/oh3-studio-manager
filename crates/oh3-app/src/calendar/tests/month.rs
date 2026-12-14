//! The month view: its toolbar label, cells, chips, clicks and zoom.

use super::*;
use crate::calendar::month::{self, Fit};
use crate::studio_colors::{contrast_mark, fill};
use crate::style::{
    BLOCK_CORNER, MONTH_CELL_PADDING, MONTH_CHIP_GAP, MONTH_CHIP_HEIGHT, MONTH_NUMBER_CIRCLE, MONTH_NUMBER_ROW,
    STRIPE_WIDTH,
};
use crate::test_support::{filled, filled_circles, shapes};
use rstest::rstest;

fn month() -> Fixture {
    Fixture::new().mode(CalendarMode::Month)
}

fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

/// The cell of `day` (German) with no bookings.
fn empty_cell(day: &str) -> String {
    format!("{day}, keine Termine")
}

#[rstest]
#[case::german("de", "Dezember 2026", ["Tag", "Woche", "Monat"])]
#[case::english("en", "December 2026", ["Day", "Week", "Month"])]
fn the_month_view_is_a_third_mode_with_the_month_as_its_range(
    #[case] locale: &str,
    #[case] label: &str,
    #[case] modes: [&str; 3],
) {
    let harness = month().harness(locale);

    harness.get_by_label(label);
    for mode in modes {
        harness.get_by_role_and_label(Role::Button, mode);
    }
    assert_eq!(harness.state().state.mode(), CalendarMode::Month);
    assert_eq!(
        harness.state().output.unwrap().range,
        CalendarView::new(CalendarMode::Month, TODAY).range()
    );
}

#[test]
fn the_mode_control_switches_to_the_month_and_the_arrows_move_by_months() {
    let mut harness = Fixture::new().harness("de");

    click(&mut harness, "Monat");
    harness.get_by_label("Dezember 2026");
    click(&mut harness, "Weiter");

    harness.get_by_label("Januar 2027");
    assert_eq!(harness.state().state.mode(), CalendarMode::Month);
}

#[test]
fn a_weekday_header_row_sits_above_the_42_day_cells() {
    let harness = month().harness("de");

    let weekdays = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
    let cells: Vec<_> = harness.query_all_by_label_contains("keine Termine").collect();
    assert_eq!(cells.len(), 42);
    let first = rect_of(&harness, Role::Button, &empty_cell("Montag, 30. November 2026"));
    let last = rect_of(&harness, Role::Button, &empty_cell("Sonntag, 10. Januar 2027"));
    for (column, weekday) in weekdays.iter().enumerate() {
        let header = rect_of(&harness, Role::Label, weekday);
        let cell = rect_of(&harness, Role::Button, &cells_of_week_row(column));
        assert!(header.bottom() <= first.top(), "{weekday}: {header:?} {first:?}");
        assert!(
            cell.x_range().contains(header.center().x),
            "{weekday}: {header:?} not over {cell:?}"
        );
    }
    assert!(last.left() > first.left() && last.top() > first.top());
    // Six rows by seven columns fill the body.
    assert!((last.right() - first.left() - 7.0 * first.width()).abs() < 1.0);
    assert!((last.bottom() - first.top() - 6.0 * first.height()).abs() < 1.0);
}

/// The label of the cell in `column` of the first row (30 November 2026 is a Monday).
fn cells_of_week_row(column: usize) -> String {
    let day = date(2026, 11, 30)
        .checked_add(jiff::Span::new().days(i64::try_from(column).unwrap()))
        .unwrap();
    empty_cell(&format::day_label(day))
}

#[test]
fn the_english_cells_and_headers_are_named_in_english() {
    let harness = month().harness("en");

    harness.get_by_role_and_label(Role::Label, "Mon");
    harness.get_by_role_and_label(Role::Label, "Sun");
    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, no bookings");
    assert_eq!(harness.query_all_by_label_contains("no bookings").count(), 42);
}

#[test]
fn day_numbers_sit_top_left_in_weak_colour_outside_the_month_and_today_on_an_accent_circle() {
    let harness = month().harness("de");
    let visuals = harness.ctx.global_style().visuals.clone();
    let cell = |label: &str| rect_of(&harness, Role::Button, &empty_cell(label));

    // 30 appears twice: 30 November (first cell), 30 December.
    let mut thirties = painted(&harness, "30");
    thirties.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()).then(a.0.left().total_cmp(&b.0.left())));
    assert_eq!(thirties.len(), 2);
    assert_eq!(thirties[0].1, visuals.weak_text_color(), "30 November is another month");
    assert_eq!(thirties[1].1, visuals.text_color(), "30 December");
    let november = cell("Montag, 30. November 2026");
    assert!(
        november.contains(thirties[0].0.min) && thirties[0].0.center().x < november.center().x,
        "{:?} not top left of {november:?}",
        thirties[0].0
    );
    assert!(thirties[0].0.center().y < november.center().y);
    // 1 January is outside too.
    let ones = painted(&harness, "1");
    assert!(ones.iter().any(|(_, color, _)| *color == visuals.weak_text_color()));
    assert!(ones.iter().any(|(_, color, _)| *color == visuals.text_color()));

    let today = cell("Montag, 14. Dezember 2026");
    let (number, color, _) = painted_one(&harness, "14");
    assert_eq!(color, visuals.selection.stroke.color);
    let circles = filled_circles(&harness, visuals.selection.bg_fill);
    assert_eq!(circles.len(), 1, "{circles:?}");
    assert!(today.contains(circles[0].0));
    assert!(
        (circles[0].0 - number.center()).length() < 2.0,
        "{circles:?} {number:?}"
    );
}

#[test]
fn a_chip_shows_time_and_title_in_the_studio_colour_inside_its_cell() {
    let harness = month()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "Shooting", Some(1)),
            booking(2, 2, TODAY, "14:30", "15:30", "Other", None),
        ])
        .harness("de");
    let blue = fill(StudioColor::Blue, dark(&harness));
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 2 Termine");

    let chip = rect_of(&harness, Role::Button, "10:00–12:00, Shooting, A");
    let (text, color, _) = painted_one(&harness, "10:00 Shooting");

    assert!(cell.contains_rect(chip), "{chip:?} not in {cell:?}");
    assert!(
        filled(&harness, blue)
            .iter()
            .any(|(rect, corner)| *rect == chip && *corner == egui::CornerRadius::same(4))
    );
    assert_eq!(color, contrast_mark(blue));
    assert!(chip.contains_rect(text), "{text:?} not in {chip:?}");
    assert!(text.height() < crate::style::BODY, "Small text: {text:?}");
    let second = rect_of(&harness, Role::Button, "14:30–15:30, Other, B");
    assert!(chip.bottom() <= second.top(), "sorted by start: {chip:?} {second:?}");
    painted_one(&harness, "14:30 Other");
}

#[test]
fn a_chip_without_a_title_shows_the_customer_then_only_the_time() {
    let mut named = booking(1, 1, TODAY, "10:00", "11:00", "", None);
    named.details = BookingDetails::parse(&RawDetails {
        customer_name: "Anna".to_owned(),
        ..RawDetails::default()
    })
    .unwrap();
    let bare = booking(2, 1, date(2026, 12, 15), "10:00", "11:00", "", None);

    let harness = month().bookings(vec![named, bare]).harness("de");

    painted_one(&harness, "10:00 Anna");
    harness.get_by_role_and_label(Role::Button, "10:00–11:00, Anna, A");
    painted_one(&harness, "10:00");
    harness.get_by_role_and_label(Role::Button, "10:00–11:00, Termin, A");
}

#[test]
fn a_booking_over_midnight_has_a_chip_on_each_day_it_touches() {
    let long = booking_between(1, 1, (TODAY, "22:00"), (date(2026, 12, 16), "10:00"), "Gala", None);

    let harness = month().bookings(vec![long]).harness("de");

    harness.get_by_role_and_label(Role::Button, "22:00–24:00, Gala, A");
    harness.get_by_role_and_label(Role::Button, "00:00–24:00, Gala, A");
    harness.get_by_role_and_label(Role::Button, "00:00–10:00, Gala, A");
    painted_one(&harness, "22:00 Gala");
    assert_eq!(painted(&harness, "00:00 Gala").len(), 2);
    harness.get_by_role_and_label(Role::Button, "Dienstag, 15. Dezember 2026, 1 Termin");
}

#[test]
fn a_cell_with_one_booking_says_booking_in_the_singular() {
    let harness = month()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "11:00", "One", None)])
        .harness("en");

    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, 1 booking");
}

#[test]
fn a_cell_names_how_many_bookings_it_holds() {
    let harness = month()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "11:00", "One", None),
            booking(2, 1, TODAY, "12:00", "13:00", "Two", None),
        ])
        .harness("en");

    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, 2 bookings");
}

#[test]
fn a_long_title_is_truncated_with_an_ellipsis_inside_the_chip() {
    let title = "A title far too long to fit into one seventh of the window";
    let harness = month()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "11:00", title, None)])
        .harness("de");
    let chip = rect_of(&harness, Role::Button, &format!("10:00–11:00, {title}, A"));

    let texts: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("10:00 A title") => Some(text),
            _ => None,
        })
        .collect();

    assert_eq!(texts.len(), 1);
    let row = texts[0].galley.rows[0].text();
    assert!(row.ends_with('…') && row.len() < texts[0].galley.text().len(), "{row}");
    assert!(chip.contains_rect(texts[0].galley.rect.translate(texts[0].pos.to_vec2())));
}

#[test]
fn a_striped_type_paints_stripes_on_its_chip_and_a_plain_one_does_not() {
    let striped = |kind| {
        let harness = month()
            .bookings(vec![booking(1, 1, TODAY, "10:00", "12:00", "Closed", Some(kind))])
            .harness("de");
        let blue = fill(StudioColor::Blue, dark(&harness));
        let stripe = crate::calendar::block::stripe_color(blue, contrast_mark(blue));
        let chip = rect_of(&harness, Role::Button, "10:00–12:00, Closed, A");
        let clips: Vec<Rect> = harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { stroke, .. } if stroke.color == stripe && stroke.width == STRIPE_WIDTH => {
                    Some(clipped.clip_rect)
                }
                _ => None,
            })
            .collect();
        (chip, clips)
    };

    let (chip, clips) = striped(2);
    assert_ne!(clips, []);
    let inside = crate::calendar::block::stripe_clip(chip, BLOCK_CORNER, STRIPE_WIDTH);
    for clip in clips {
        assert!(inside.contains_rect(clip), "{clip:?} outside {inside:?}");
    }
    assert_eq!(striped(1).1, []);
}

/// Five bookings on the 14th, more than a cell has room for.
fn crowded() -> Fixture {
    month().bookings(
        (0..5)
            .map(|n| {
                booking(
                    n + 1,
                    1,
                    TODAY,
                    &format!("{:02}:00", 10 + n),
                    &format!("{:02}:30", 10 + n),
                    &format!("T{n}"),
                    None,
                )
            })
            .collect(),
    )
}

#[rstest]
#[case::german("de", "weitere")]
#[case::english("en", "more")]
fn a_crowded_cell_shows_the_chips_that_fit_then_a_plus_n_line_in_the_accent_colour(
    #[case] locale: &str,
    #[case] word: &str,
) {
    let harness = crowded().harness(locale);
    let cell = harness
        .query_all_by_label_contains(if locale == "de" { "5 Termine" } else { "5 bookings" })
        .next()
        .unwrap()
        .rect();
    let Fit { shown, more } = month::fit(5, cell.height());

    assert!(more > 0 && shown > 0, "{shown} {more}");
    let chips = (0..5)
        .filter(|n| {
            harness
                .query_by_label_contains(&format!(", T{n}, A"))
                .is_some_and(|node| cell.contains_rect(node.rect()))
        })
        .count();
    assert_eq!(chips, shown, "only the chips that are drawn are buttons");
    let visible: usize = (0..5)
        .filter(|n| !painted(&harness, &format!("1{n}:00 T{n}")).is_empty())
        .count();
    assert_eq!(visible, shown);
    let label = format!("+{more} {word}");
    let (rect, color, _) = painted_one(&harness, &label);
    assert_eq!(color, harness.ctx.global_style().visuals.hyperlink_color);
    assert!(cell.contains_rect(rect));
    harness.get_by_role_and_label(Role::Button, &label);
}

#[test]
fn a_cell_with_room_for_all_its_chips_has_no_more_line() {
    let harness = month()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "11:00", "One", None)])
        .harness("de");

    assert!(harness.query_by_label_contains("weitere").is_none());
}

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
fn chips_are_inset_by_the_padding_start_below_the_number_row_and_stack_with_a_gap() {
    let harness = month()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "11:00", "One", None),
            booking(2, 1, TODAY, "12:00", "13:00", "Two", None),
        ])
        .harness("de");
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 2 Termine");

    let first = rect_of(&harness, Role::Button, "10:00–11:00, One, A");
    let second = rect_of(&harness, Role::Button, "12:00–13:00, Two, A");

    let expected = Rect::from_min_max(
        egui::pos2(cell.left() + MONTH_CELL_PADDING, cell.top() + MONTH_NUMBER_ROW),
        egui::pos2(
            cell.right() - MONTH_CELL_PADDING,
            cell.top() + MONTH_NUMBER_ROW + MONTH_CHIP_HEIGHT,
        ),
    );
    assert!(
        first.min.distance(expected.min) < 0.01 && first.max.distance(expected.max) < 0.01,
        "{first:?} {expected:?}"
    );
    let second_top = expected.bottom() + MONTH_CHIP_GAP;
    assert!((second.top() - second_top).abs() < 0.01, "{second:?}");
    assert!((second.height() - MONTH_CHIP_HEIGHT).abs() < 0.01);
    assert!((second.left() - first.left()).abs() < 0.01 && (second.right() - first.right()).abs() < 0.01);
}

#[test]
fn the_plus_n_line_sits_on_the_line_after_the_last_chip_inset_by_the_padding() {
    let harness = crowded().harness("de");
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Termine");
    let Fit { shown, more } = month::fit(5, cell.height());

    let line = rect_of(&harness, Role::Button, &format!("+{more} weitere"));
    let (text, _, _) = painted_one(&harness, &format!("+{more} weitere"));

    let top =
        cell.top() + MONTH_NUMBER_ROW + f32::from(u8::try_from(shown).unwrap()) * (MONTH_CHIP_HEIGHT + MONTH_CHIP_GAP);
    assert!(
        (line.top() - top).abs() < 0.01 && (line.height() - MONTH_CHIP_HEIGHT).abs() < 0.01,
        "{line:?}"
    );
    assert!((line.left() - (cell.left() + MONTH_CELL_PADDING)).abs() < 0.01);
    assert!(
        (text.left() - (line.left() + MONTH_CELL_PADDING)).abs() < 2.0,
        "{text:?} {line:?}"
    );
    assert!((text.center().y - line.center().y).abs() < 2.0, "{text:?} {line:?}");
}

#[test]
fn a_cell_too_short_for_any_chip_shows_the_plus_n_line_right_aligned_in_the_number_row() {
    let harness = crowded().weeks(6).harness_sized("de", vec2(SIZE.x, 300.0));
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Termine");
    assert_eq!(month::capacity(cell.height()), 0, "{cell:?}");

    let line = rect_of(&harness, Role::Button, "+5 weitere");

    assert!(cell.contains_rect(line), "{line:?} in {cell:?}");
    assert!(line.bottom() <= cell.top() + MONTH_NUMBER_ROW + 0.01, "{line:?}");
    assert!(
        (line.right() - (cell.right() - MONTH_CELL_PADDING)).abs() < 0.01,
        "{line:?}"
    );
    let (text, _, _) = painted_one(&harness, "+5 weitere");
    assert!(cell.contains_rect(text), "{text:?} in {cell:?}");
    assert!(text.right() <= line.right() + 0.01 && text.right() > line.right() - MONTH_CELL_PADDING - 2.0);
}

#[test]
fn the_day_number_is_centred_in_its_slot_at_the_top_left_of_the_cell() {
    let harness = month().harness("de");
    let cell = rect_of(&harness, Role::Button, &empty_cell("Dienstag, 15. Dezember 2026"));
    let centre = cell.min
        + vec2(
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
        );

    let (number, _, _) = painted_one(&harness, "15");

    assert!(
        (number.center() - centre).length() < 2.0,
        "{number:?} not at {centre:?}"
    );
    let today = rect_of(&harness, Role::Button, &empty_cell("Montag, 14. Dezember 2026"));
    let circles = filled_circles(&harness, harness.ctx.global_style().visuals.selection.bg_fill);
    let expected = today.min
        + vec2(
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
        );
    assert!((circles[0].0 - expected).length() < 0.01, "{circles:?} {expected:?}");
    assert!((circles[0].1 - MONTH_NUMBER_CIRCLE).abs() < 0.01);
}
