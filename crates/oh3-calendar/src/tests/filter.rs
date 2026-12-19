//! The studio filter chips on the Overview.

use super::*;
use crate::style::{FILTER_CHIP_HEIGHT, FILTER_CHIP_MAX_TEXT};
use egui::accesskit::Toggled;
use oh3_ui::studio_colors::fill;
use oh3_ui::style::{CALENDAR_DOT, FILTER_CHIP_GAP, FILTER_CHIP_PADDING};
use oh3_ui::test_support::{filled, filled_circles, shapes};

fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

/// The filter chip of the studio `name`.
fn chip(harness: &Harness<'static, Fixture>, name: &str) -> Rect {
    rect_of(harness, Role::CheckBox, name)
}

fn selected(harness: &Harness<'static, Fixture>, name: &str) -> Option<Toggled> {
    harness
        .get_by_role_and_label(Role::CheckBox, name)
        .accesskit_node()
        .toggled()
}

fn toggle(harness: &mut Harness<'static, Fixture>, name: &str) {
    harness.get_by_role_and_label(Role::CheckBox, name).click();
    harness.run();
}

#[test]
fn the_overview_has_a_chip_per_studio_in_sidebar_order_under_the_toolbar_all_selected() {
    let harness = Fixture::new()
        .studios(vec![
            coloured(2, "B", StudioColor::Orange),
            coloured(1, "A", StudioColor::Blue),
            coloured(3, "C", StudioColor::Green),
        ])
        .harness("de");

    let chips: Vec<_> = ["B", "A", "C"].map(|name| chip(&harness, name)).into();

    assert!(
        chips[0].right() <= chips[1].left() && chips[1].right() <= chips[2].left(),
        "{chips:?}"
    );
    for (rect, name) in chips.iter().zip(["B", "A", "C"]) {
        assert!(rect.height() >= 44.0, "{name}: {rect:?}");
        assert_eq!(selected(&harness, name), Some(Toggled::True), "{name}");
    }
    let toolbar = rect_of(&harness, Role::Button, "Heute");
    let header = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!(
        toolbar.bottom() <= chips[0].top() && chips[0].bottom() <= header.top(),
        "{toolbar:?} {chips:?} {header:?}"
    );
}

#[test]
fn a_studio_page_has_no_chips() {
    let harness = Fixture::new().scope(Scope::Studio(id(1))).harness("de");

    assert_eq!(harness.query_all_by_role(Role::CheckBox).count(), 0);
}

#[test]
fn many_studios_wrap_onto_more_rows() {
    let studios = (1..=14)
        .map(|n| coloured(n, &format!("Studio number {n}"), StudioColor::Blue))
        .collect();
    let harness = Fixture::new().studios(studios).harness("de");

    let tops: Vec<f32> = harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| node.rect().top())
        .collect();

    assert_eq!(tops.len(), 14);
    assert!(tops.iter().any(|top| *top > tops[0] + 1.0), "{tops:?}");
    assert!(tops.iter().all(|top| *top <= SIZE.y), "inside the window: {tops:?}");
}

#[test]
fn a_selected_chip_is_filled_with_a_dot_and_normal_text_and_a_deselected_one_is_an_outline_with_a_hollow_dot_and_weak_text()
 {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let visuals = harness.ctx.global_style().visuals.clone();
    let blue = fill(StudioColor::Blue, dark(&harness));
    let on = chip(&harness, "A");
    let off = chip(&harness, "B");
    toggle(&mut harness, "B");

    let fills = filled_rects(&harness, visuals.widgets.inactive.weak_bg_fill);
    assert!(fills.contains(&on), "{fills:?} lack {on:?}");
    assert!(!fills.contains(&off), "the deselected chip is not filled");
    assert_eq!(painted_one(&harness, "A").1, visuals.text_color());
    assert_eq!(painted_one(&harness, "B").1, visuals.weak_text_color());
    let dots = filled_circles(&harness, blue);
    assert_eq!(dots.len(), 1, "A's dot is filled");
    assert!(on.contains(dots[0].0));
    let orange = fill(StudioColor::Orange, dark(&harness));
    assert_eq!(filled_circles(&harness, orange), []);
    let hollow: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Circle(circle)
                if circle.stroke.color == orange && circle.fill == egui::Color32::TRANSPARENT =>
            {
                Some(circle.center)
            }
            _ => None,
        })
        .collect();
    assert_eq!(hollow.len(), 1, "B's dot is a ring");
    assert!(off.contains(hollow[0]));
}

fn filled_rects(harness: &Harness<'static, Fixture>, color: Color32) -> Vec<Rect> {
    filled(harness, color).into_iter().map(|(rect, _)| rect).collect()
}

#[test]
fn tapping_a_chip_toggles_it() {
    let mut harness = Fixture::new().harness("de");

    toggle(&mut harness, "A");
    assert_eq!(selected(&harness, "A"), Some(Toggled::False));
    assert_eq!(selected(&harness, "B"), Some(Toggled::True));

    toggle(&mut harness, "A");
    assert_eq!(selected(&harness, "A"), Some(Toggled::True));
}

#[test]
fn a_hidden_studio_loses_its_column_in_the_combined_day_view() {
    let mut harness = Fixture::new().mode(CalendarMode::Day).harness("de");
    let (a, b) = (rect_of(&harness, Role::Label, "A"), rect_of(&harness, Role::Label, "B"));
    assert!(b.left() > a.left());

    toggle(&mut harness, "A");

    assert!(harness.query_by_role_and_label(Role::Label, "A").is_none());
    let b_after = rect_of(&harness, Role::Label, "B");
    assert!(b_after.left() < a.left() + 40.0, "B takes the whole width: {b_after:?}");
}

#[test]
fn a_hidden_studios_entries_vanish_in_the_week_and_come_back() {
    let mut harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            entry(2, 2, TODAY, "10:00", "12:00", "Of B", None),
        ])
        .harness("de");

    toggle(&mut harness, "A");

    assert!(harness.query_by_label_contains("Of A").is_none());
    harness.get_by_role_and_label(Role::Button, "Of B, 10:00–12:00, B");
    toggle(&mut harness, "A");
    harness.get_by_role_and_label(Role::Button, "Of A, 10:00–12:00, A");
}

#[test]
fn a_hidden_studios_entries_vanish_in_the_month() {
    let mut harness = Fixture::new()
        .mode(CalendarMode::Month)
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            entry(2, 2, TODAY, "10:00", "12:00", "Of B", None),
        ])
        .harness("de");
    harness.get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026, 2 Einträge");

    toggle(&mut harness, "A");

    assert!(harness.query_by_label_contains("Of A").is_none());
    harness.get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026, 1 Eintrag");
}

#[rstest::rstest]
#[case::day(CalendarMode::Day)]
#[case::week(CalendarMode::Week)]
#[case::month(CalendarMode::Month)]
fn with_every_studio_hidden_the_grid_says_so(#[case] mode: CalendarMode) {
    let mut harness = Fixture::new().mode(mode).harness("de");

    toggle(&mut harness, "A");
    assert!(
        harness.query_by_label("Keine Studios ausgewählt").is_none(),
        "one is left"
    );
    toggle(&mut harness, "B");

    harness.get_by_label("Keine Studios ausgewählt");
    // The chips stay, to bring the studios back.
    assert_eq!(selected(&harness, "A"), Some(Toggled::False));
    toggle(&mut harness, "A");
    assert!(harness.query_by_label("Keine Studios ausgewählt").is_none());
}

#[test]
fn the_hint_is_in_english_too_and_a_calendar_without_studios_keeps_its_own() {
    let mut harness = Fixture::new().harness("en");
    toggle(&mut harness, "A");
    toggle(&mut harness, "B");
    harness.get_by_label("No studios selected");

    let harness = Fixture::new().studios(Vec::new()).harness("en");

    harness.get_by_label("Add a studio first");
    assert!(harness.query_by_label("No studios selected").is_none());
    assert_eq!(harness.query_all_by_role(Role::CheckBox).count(), 0);
}

#[test]
fn hiding_studios_does_not_change_the_range_the_calendar_reports() {
    let mut harness = Fixture::new().harness("de");
    let range = harness.state().output.unwrap().range;

    toggle(&mut harness, "A");

    assert_eq!(harness.state().output.unwrap().range, range);
}

#[test]
fn a_studio_added_later_starts_visible_and_the_hidden_ones_stay_hidden() {
    let mut harness = Fixture::new().mode(CalendarMode::Day).harness("de");
    toggle(&mut harness, "A");

    harness.state_mut().studios.push(coloured(3, "C", StudioColor::Green));
    harness.run();

    assert_eq!(selected(&harness, "C"), Some(Toggled::True));
    assert_eq!(selected(&harness, "A"), Some(Toggled::False));
    harness.get_by_role_and_label(Role::Label, "C");
    assert!(harness.query_by_role_and_label(Role::Label, "A").is_none());
}

#[test]
fn a_deleted_studio_is_forgotten_so_the_same_one_added_again_is_visible() {
    let mut harness = Fixture::new().harness("de");
    toggle(&mut harness, "A");

    let removed = harness.state_mut().studios.remove(0);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::CheckBox, "A").is_none());
    harness.state_mut().studios.insert(0, removed);
    harness.run();

    assert_eq!(selected(&harness, "A"), Some(Toggled::True));
}

/// The painted name `name` of a chip, below the chip row's top: its rect.
fn name_in(harness: &Harness<'static, Fixture>, chip: Rect, name: &str) -> Rect {
    let found: Vec<_> = painted(harness, name)
        .into_iter()
        .filter(|(rect, ..)| chip.contains_rect(*rect))
        .collect();
    assert_eq!(found.len(), 1, "{name} in {chip:?}: {found:?}");
    found[0].0
}

#[test]
fn a_chip_is_a_pill_with_its_dot_then_its_name_centred_in_it() {
    let harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let chip = chip(&harness, "A");
    let name = name_in(&harness, chip, "A");
    let dark = dark(&harness);
    let dots = filled_circles(&harness, fill(StudioColor::Blue, dark));

    assert_eq!(chip.height(), FILTER_CHIP_HEIGHT);
    let width = 2.0 * FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP + name.width();
    assert!((chip.width() - width).abs() < 0.5, "{chip:?} {name:?}");
    assert_eq!(dots.len(), 1);
    let centre = pos2(chip.left() + FILTER_CHIP_PADDING + CALENDAR_DOT / 2.0, chip.center().y);
    assert!((dots[0].0 - centre).length() < 0.5, "{dots:?} {chip:?}");
    assert_eq!(dots[0].1, CALENDAR_DOT);
    assert!((name.left() - (chip.left() + FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP)).abs() < 0.5);
    assert!((name.center().y - chip.center().y).abs() < 0.5, "{name:?} {chip:?}");
    let pill = filled(
        &harness,
        harness.ctx.global_style().visuals.widgets.inactive.weak_bg_fill,
    );
    assert!(pill.contains(&(chip, egui::CornerRadius::same(22))), "{pill:?}");
}

#[test]
fn a_hollow_dot_is_a_ring_of_the_same_outer_size_as_the_filled_one() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    toggle(&mut harness, "B");
    let orange = fill(StudioColor::Orange, dark(&harness));
    let off = chip(&harness, "B");

    let rings: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Circle(circle) if circle.stroke.color == orange => Some(circle),
            _ => None,
        })
        .collect();

    assert_eq!(rings.len(), 1);
    let ring = &rings[0];
    let centre = pos2(off.left() + FILTER_CHIP_PADDING + CALENDAR_DOT / 2.0, off.center().y);
    assert!((ring.center - centre).length() < 0.5, "{:?} {off:?}", ring.center);
    // The stroke is centred on the radius: outer size = diameter of the filled dot.
    assert!(
        (2.0 * (ring.radius + ring.stroke.width / 2.0) - CALENDAR_DOT).abs() < 1e-3,
        "{ring:?}"
    );
}

#[test]
fn chips_sit_a_gap_apart_across_and_down() {
    let studios = (1..=14)
        .map(|n| coloured(n, &format!("Studio number {n}"), StudioColor::Blue))
        .collect();
    let harness = Fixture::new().studios(studios).harness("de");
    let rects: Vec<Rect> = harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| node.rect())
        .collect();

    assert!(
        (rects[1].left() - rects[0].right() - FILTER_CHIP_GAP).abs() < 0.5,
        "{rects:?}"
    );
    let second_row = rects.iter().find(|rect| rect.top() > rects[0].top() + 1.0).unwrap();
    assert!(
        (second_row.top() - rects[0].bottom() - FILTER_CHIP_GAP).abs() < 0.5,
        "{second_row:?} {:?}",
        rects[0]
    );
    assert!((second_row.left() - rects[0].left()).abs() < 0.5);
}

#[test]
fn a_long_name_is_cut_at_the_widest_text_and_in_a_narrow_window_at_the_row() {
    let long = "A studio with a name far longer than any chip may be, to be cut with an ellipsis at the end";
    let wide = Fixture::new()
        .studios(vec![coloured(1, long, StudioColor::Blue)])
        .harness("de");
    let cut = chip(&wide, long);
    assert!(
        (cut.width() - (2.0 * FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP + FILTER_CHIP_MAX_TEXT)).abs()
            < 12.0,
        "{cut:?}"
    );
    assert!(cut.width() > 2.0 * FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP + FILTER_CHIP_MAX_TEXT - 12.0);

    let narrow = Fixture::new()
        .studios(vec![coloured(1, long, StudioColor::Blue)])
        .harness_sized("de", vec2(260.0, 700.0));
    let cut = chip(&narrow, long);
    // The row is the window less the harness's 8-pt margin on each side.
    assert!(cut.right() <= 260.0 - 8.0 + 0.5, "{cut:?}");
    assert!(
        cut.width() > 260.0 - 16.0 - 12.0 - 8.0,
        "the chip fills the row: {cut:?}"
    );
}
