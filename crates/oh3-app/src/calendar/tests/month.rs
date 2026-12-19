//! The month view's layout and painting: its toolbar label, cells, chips and "+N" line. Clicks, zoom and scrolling
//! are in `month_use`.

use super::*;
use crate::calendar::month::{self, Fit};
use oh3_ui::format;
use oh3_ui::studio_colors::{contrast_mark, fill};
use oh3_ui::style::{
    BLOCK_CORNER, DOT_RADIUS, MONTH_CELL_PADDING, MONTH_CHIP_GAP, MONTH_CHIP_HEIGHT, MONTH_NUMBER_CIRCLE,
    MONTH_NUMBER_ROW,
};
use oh3_ui::test_support::{filled, filled_circles, shapes};
use rstest::rstest;

pub(super) fn month() -> Fixture {
    Fixture::new().mode(CalendarMode::Month)
}

fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

/// The cell of `day` (German) with no entries.
pub(super) fn empty_cell(day: &str) -> String {
    format!("{day}, keine Einträge")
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
    let cells: Vec<_> = harness.query_all_by_label_contains("keine Einträge").collect();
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
    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, no entries");
    assert_eq!(harness.query_all_by_label_contains("no entries").count(), 42);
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
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Shooting", Some(1)),
            entry(2, 2, TODAY, "14:30", "15:30", "Other", None),
        ])
        .harness("de");
    let blue = fill(StudioColor::Blue, dark(&harness));
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 2 Einträge");

    let chip = rect_of(&harness, Role::Button, "Shooting, 10:00–12:00, A, Event");
    let (text, color, _) = painted_one(&harness, "10:00 Shooting");

    assert!(cell.contains_rect(chip), "{chip:?} not in {cell:?}");
    assert!(
        filled(&harness, blue)
            .iter()
            .any(|(rect, corner)| *rect == chip && *corner == egui::CornerRadius::same(4))
    );
    assert_eq!(color, contrast_mark(blue));
    assert!(chip.contains_rect(text), "{text:?} not in {chip:?}");
    assert!(text.height() < oh3_ui::style::BODY, "Small text: {text:?}");
    let second = rect_of(&harness, Role::Button, "Other, 14:30–15:30, B");
    assert!(chip.bottom() <= second.top(), "sorted by start: {chip:?} {second:?}");
    painted_one(&harness, "14:30 Other");
}

#[test]
fn a_chip_without_a_title_shows_only_the_time() {
    let named = entry(1, 1, TODAY, "10:00", "11:00", "Anna", None);
    let bare = entry(2, 1, date(2026, 12, 15), "10:00", "11:00", "", None);

    let harness = month().entries(vec![named, bare]).harness("de");

    painted_one(&harness, "10:00 Anna");
    harness.get_by_role_and_label(Role::Button, "Anna, 10:00–11:00, A");
    painted_one(&harness, "10:00");
    harness.get_by_role_and_label(Role::Button, "Eintrag, 10:00–11:00, A");
}

#[rstest::rstest]
#[case::german("de", "Eintrag, 10:00–12:00, A, Event")]
#[case::english("en", "Entry, 10:00–12:00, A, Event")]
fn an_untitled_chip_is_named_like_a_block_with_its_type_last(#[case] locale: &str, #[case] name: &str) {
    let harness = month()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "", Some(1))])
        .harness(locale);

    harness.get_by_role_and_label(Role::Button, name);
}

#[test]
fn an_entry_over_midnight_has_a_chip_on_each_day_it_touches() {
    let long = entry_between(1, 1, (TODAY, "22:00"), (date(2026, 12, 16), "10:00"), "Gala", None);

    let harness = month().entries(vec![long]).harness("de");

    harness.get_by_role_and_label(Role::Button, "Gala, 22:00–24:00, A");
    harness.get_by_role_and_label(Role::Button, "Gala, 00:00–24:00, A");
    harness.get_by_role_and_label(Role::Button, "Gala, 00:00–10:00, A");
    painted_one(&harness, "22:00 Gala");
    assert_eq!(painted(&harness, "00:00 Gala").len(), 2);
    harness.get_by_role_and_label(Role::Button, "Dienstag, 15. Dezember 2026, 1 Eintrag");
}

#[test]
fn a_cell_with_one_entry_says_entry_in_the_singular() {
    let harness = month()
        .entries(vec![entry(1, 1, TODAY, "10:00", "11:00", "One", None)])
        .harness("en");

    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, 1 entry");
}

#[test]
fn a_cell_names_how_many_entries_it_holds() {
    let harness = month()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "11:00", "One", None),
            entry(2, 1, TODAY, "12:00", "13:00", "Two", None),
        ])
        .harness("en");

    harness.get_by_role_and_label(Role::Button, "Monday 14 December 2026, 2 entries");
}

#[test]
fn a_long_title_is_truncated_with_an_ellipsis_inside_the_chip() {
    let title = "A title far too long to fit into one seventh of the window";
    let harness = month()
        .entries(vec![entry(1, 1, TODAY, "10:00", "11:00", title, None)])
        .harness("de");
    let chip = rect_of(&harness, Role::Button, &format!("{title}, 10:00–11:00, A"));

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
fn a_dotted_type_paints_dots_on_its_chip_and_a_plain_one_does_not() {
    let dotted = |kind, name: &str| {
        let mut fixture = month().entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Closed", Some(kind))]);
        fixture.types[1].pattern = TypePattern::Dots;
        let harness = fixture.harness("de");
        let blue = fill(StudioColor::Blue, dark(&harness));
        let color = oh3_ui::type_patterns::color(blue, contrast_mark(blue));
        let chip = rect_of(&harness, Role::Button, &format!("Closed, 10:00–12:00, A, {name}"));
        let centres: Vec<Pos2> = shapes(&harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Circle(circle) if circle.fill == color && circle.radius == DOT_RADIUS => {
                    Some(circle.center)
                }
                _ => None,
            })
            .collect();
        (chip, centres)
    };

    let (chip, centres) = dotted(2, "Blockiert");
    assert_ne!(centres, []);
    let inside = oh3_ui::type_patterns::clip(chip, BLOCK_CORNER, TypePattern::Dots);
    for centre in centres {
        assert!(inside.contains(centre), "{centre:?} outside {inside:?}");
    }
    assert_eq!(dotted(1, "Event").1, []);
}

/// Five entries on the 14th, more than a cell has room for.
pub(super) fn crowded() -> Fixture {
    month().entries(
        (0..5)
            .map(|n| {
                entry(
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
        .query_all_by_label_contains(if locale == "de" { "5 Einträge" } else { "5 entries" })
        .next()
        .unwrap()
        .rect();
    let Fit { shown, more } = month::fit(5, cell.height());

    assert!(more > 0 && shown > 0, "{shown} {more}");
    let chips = (0..5)
        .filter(|n| {
            harness
                .query_by_label_contains(&format!("T{n}, "))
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
        .entries(vec![entry(1, 1, TODAY, "10:00", "11:00", "One", None)])
        .harness("de");

    assert!(harness.query_by_label_contains("weitere").is_none());
}

#[test]
fn chips_are_inset_by_the_padding_start_below_the_number_row_and_stack_with_a_gap() {
    let harness = month()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "11:00", "One", None),
            entry(2, 1, TODAY, "12:00", "13:00", "Two", None),
        ])
        .harness("de");
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 2 Einträge");

    let first = rect_of(&harness, Role::Button, "One, 10:00–11:00, A");
    let second = rect_of(&harness, Role::Button, "Two, 12:00–13:00, A");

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
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Einträge");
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
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Einträge");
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

#[rstest]
#[case::right_of_the_number(400.0)]
#[case::on_a_line_of_its_own(900.0)]
fn the_plus_n_line_is_the_number_alone_in_a_cell_too_narrow_for_the_words(#[case] height: f32) {
    // At this width the words fit the line, but not beside its text inset.
    let harness = crowded().weeks(6).harness_sized("de", vec2(520.0, height));
    let cell = rect_of(&harness, Role::Button, "Montag, 14. Dezember 2026, 5 Einträge");
    let low = month::capacity(cell.height()) == 0;
    assert_eq!(low, height < 500.0, "{cell:?}");
    let Fit { more, .. } = month::fit(5, cell.height());

    // Screen readers hear the whole text.
    let line = rect_of(&harness, Role::Button, &format!("+{more} weitere"));
    let (text, _, _) = painted_one(&harness, &format!("+{more}"));

    assert_eq!(painted(&harness, &format!("+{more} weitere")), []);
    assert!(
        text.left() >= line.left() - 0.01 && text.right() <= line.right() + 0.01,
        "{text:?} {line:?}"
    );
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

#[test]
fn a_chip_without_a_title_shows_and_is_named_by_its_customer() {
    let harness = super::blocks::for_customers(month()).harness("de");

    for (name, text) in [
        ("Anna, 10:00–13:00, A", "10:00 Anna"),
        ("Berta, 14:00–17:00, A, Buchung bestätigt", "14:00 Berta"),
    ] {
        let chip = rect_of(&harness, Role::Button, name);
        assert!(chip.contains_rect(painted_one(&harness, text).0), "{name}");
    }
}
