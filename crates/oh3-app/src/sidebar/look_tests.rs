//! View tests of how the sidebar looks and scrolls: sizes, text placement, dots, fills, the scroll area and the
//! margin to the page. The navigation tests and their helpers are in `tests.rs`.

use super::*;
use crate::app::OH3App;
use crate::style::{CONTENT_MARGIN, SUB_ROW_HEIGHT};
use crate::test_support::{click_sidebar, sidebar_button};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_phosphor::regular::PLUS;
use oh3_core::StudioColor;
use oh3_ui::studio_colors;
use oh3_ui::style::{ICON_HIGHLIGHT_GAP, ROW_HEIGHT, SIDEBAR_WIDTH};
use oh3_ui::test_support::{coloured, filled_circles, filled_rects as filled, shapes, studio};
use rstest::rstest;

use super::tests::*;

#[test]
fn rows_and_chevrons_have_touch_sizes_and_the_sidebar_its_width() {
    let (studios, long) = a_and_long();
    let harness = studios_open(studios);

    let overview = harness.get_by_role_and_label(Role::Button, "Übersicht").rect();
    let studio_row = sidebar_button(&harness, "A").rect();
    let long_row = sidebar_button(&harness, &long).rect();
    let chevron = harness.get_by_role_and_label(Role::Button, "Studios zuklappen").rect();

    assert!((overview.height() - ROW_HEIGHT).abs() < 0.5, "{overview:?}");
    // The Overview row spans the sidebar, less the 1-pt separator line (kittest insets the window by 8 pt).
    assert!((overview.width() - SIDEBAR_WIDTH).abs() <= 1.0, "{overview:?}");
    assert!((studio_row.height() - SUB_ROW_HEIGHT).abs() < 0.5, "{studio_row:?}");
    assert!((long_row.height() - SUB_ROW_HEIGHT).abs() < 0.5, "{long_row:?}");
    assert_eq!(long_row.right(), overview.right(), "{long_row:?}");
    assert_eq!(chevron.size(), egui::vec2(ROW_HEIGHT, ROW_HEIGHT));
}

/// The first painted text `matches` accepts, and where it was painted.
fn painted_text(
    harness: &Harness<'static, OH3App>,
    matches: impl Fn(&str) -> bool,
) -> (std::sync::Arc<egui::Galley>, Rect) {
    let found = shapes(harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(text) if matches(text.galley.text()) => {
            Some((text.galley.clone(), text.galley.rect.translate(text.pos.to_vec2())))
        }
        _ => None,
    });
    found.expect("text painted")
}

#[test]
fn row_text_is_inset_centred_and_truncated_before_the_rows_end_also_after_a_dot() {
    let (studios, long) = a_and_long();
    let harness = studios_open(studios);

    let (overview, a, long_row) = (rect(&harness, "Übersicht"), rect(&harness, "A"), rect(&harness, &long));
    let (_, overview_text) = painted_text(&harness, |text| text == "Übersicht");
    let (_, a_text) = painted_text(&harness, |text| text == "A");
    let (long_galley, long_text) = painted_text(&harness, |text| text.starts_with("WWW"));

    assert_eq!(overview_text.left(), overview.left() + HIGHLIGHT_INSET.x + TEXT_PADDING);
    assert!(
        (overview_text.center().y - overview.center().y).abs() < 0.5,
        "{overview_text:?}"
    );
    // A studio's name follows the leading slot holding its colour dot.
    assert_eq!(
        a_text.left(),
        a.left() + HIGHLIGHT_INSET.x + TEXT_PADDING + SUB_INDENT + slot(&harness) + 8.0
    );
    assert!(long_galley.elided);
    // As far from the highlight's right edge as the text is from its left edge.
    let end = long_row.right() - HIGHLIGHT_INSET.x - TEXT_PADDING;
    let wrap_end = long_text.left() + long_galley.job.wrap.max_width;
    assert!((wrap_end - end).abs() < 0.01, "truncated at {wrap_end}, not {end}");
    assert!(
        (end - BODY..=end).contains(&long_text.right()),
        "{long_text:?} ends not just before {end}"
    );
}

/// The width of the sidebar's leading slot: the add row's plus as painted.
fn slot(harness: &Harness<'static, OH3App>) -> f32 {
    let plus = shapes(harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(text) if text.galley.text() == PLUS && text.pos.x < SIDEBAR_WIDTH => {
            Some(text.galley.size().x)
        }
        _ => None,
    });
    plus.expect("the add row's plus painted")
}

/// A 10-point dot of each studio's colour sits centred in the leading slot left of its name, centred in the row; the
/// name starts 8 points after the slot. No other row has a dot.
#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn studio_rows_show_a_dot_of_their_colour_before_the_name(#[case] theme: egui::Theme) {
    let mut harness = studios_open(vec![
        coloured(1, "A", StudioColor::Red),
        coloured(2, "B", StudioColor::Teal),
    ]);
    harness.ctx.set_theme(theme);
    harness.run();
    let dark = theme == egui::Theme::Dark;

    for (label, color) in [("A", StudioColor::Red), ("B", StudioColor::Teal)] {
        let row = rect(&harness, label);
        let (_, text) = painted_text(&harness, |text| text == label);
        let dots: Vec<_> = filled_circles(&harness, studio_colors::fill(color, dark))
            .into_iter()
            .filter(|(centre, _)| centre.x < SIDEBAR_WIDTH)
            .collect();
        assert_eq!(dots.len(), 1, "{label}: {dots:?}");
        let (centre, diameter) = dots[0];
        assert_eq!(diameter, 10.0, "{label}");
        // Centred in the leading slot (as wide as the add row's plus) at the text inset; the name 8 points after it.
        let slot_left = row.left() + HIGHLIGHT_INSET.x + TEXT_PADDING + SUB_INDENT;
        assert_eq!(centre.x, slot_left + slot(&harness) / 2.0, "{label}");
        assert!(
            (centre.y - row.center().y).abs() < 0.5,
            "{label}: {centre:?} in {row:?}"
        );
        assert_eq!(text.left(), slot_left + slot(&harness) + 8.0, "{label}");
    }
    let sidebar_circles = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Circle(c) if c.center.x < SIDEBAR_WIDTH))
        .count();
    assert_eq!(sidebar_circles, 2, "circles on rows other than the studios'");
}

#[test]
fn the_selected_and_the_hovered_row_are_filled() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    harness.get_by_role_and_label(Role::Button, "A").hover();
    harness.run();

    let visuals = harness.ctx.global_style().visuals.clone();
    // The studio page's calendar fills its selected mode segment the same way; only the sidebar counts here.
    let selected: Vec<_> = filled(&harness, visuals.selection.bg_fill)
        .into_iter()
        .filter(|fill| fill.center().x < SIDEBAR_WIDTH)
        .collect();
    assert_eq!(selected, [rect(&harness, "B").shrink2(HIGHLIGHT_INSET)]);
    assert_eq!(
        filled(&harness, visuals.widgets.hovered.weak_bg_fill),
        [rect(&harness, "A").shrink2(HIGHLIGHT_INSET)]
    );
}

#[test]
fn a_hovered_chevron_is_filled_inside_the_rows_inset() {
    let (mut harness, _worker) = harness("de");

    harness
        .get_by_role_and_label(Role::Button, "Studios aufklappen")
        .hover();
    harness.run();

    let chevron = rect(&harness, "Studios aufklappen");
    let button = chevron
        .with_max_x(chevron.right() - HIGHLIGHT_INSET.x)
        .shrink(ICON_HIGHLIGHT_GAP);
    let hovered = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    assert_eq!(filled(&harness, hovered), [button]);
}

#[test]
fn the_sidebar_scrolls_when_its_rows_are_taller_than_the_window() {
    let mut harness = studios_open((1..=30).map(|id| studio(id, &format!("S{id}"))).collect());

    sidebar_button(&harness, "S30").scroll_to_me();
    harness.run();

    let last = sidebar_button(&harness, "S30").rect();
    assert!(last.bottom() <= 600.0, "{last:?}");
}

#[test]
fn tabbing_down_the_sidebar_scrolls_the_focused_row_into_view() {
    let mut harness = studios_open((1..=30).map(|id| studio(id, &format!("S{id}"))).collect());
    sidebar_button(&harness, "Übersicht").focus();
    harness.run();

    // Overview, Studios, its chevron, then the studio rows: the 30th is far below the 600-point window.
    for _ in 0..33 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(10); // the scroll animates
    }

    let focused = harness
        .query_all_by_role(Role::Button)
        .find(|node| node.accesskit_node().is_focused())
        .expect("a focused button");
    let rect = focused.rect();
    assert!(rect.top() >= 0.0 && rect.bottom() <= 600.0, "{rect:?}");
    assert!(rect.center().x < SIDEBAR_WIDTH, "{rect:?} not in the sidebar");
    assert!(rect.top() > 300.0, "{rect:?}: nothing scrolled?");
}

/// Clicks with the primary button at `pos`, the pointer having moved there first.
fn click_at(harness: &mut Harness<'static, OH3App>, pos: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    harness.run();
}

#[test]
fn the_chevrons_right_edge_toggles_even_when_the_sidebar_scrolls() {
    let mut harness = studios_open((1..=30).map(|id| studio(id, &format!("S{id}"))).collect());
    let chevron = rect(&harness, "Studios zuklappen");

    click_at(&mut harness, egui::pos2(chevron.right() - 3.0, chevron.center().y));

    assert!(!has_button(&harness, "S1"), "the submenu is still open");
}

#[test]
fn the_page_keeps_the_content_margin_from_the_sidebar() {
    let (harness, _worker) = harness("de");

    let overview = rect(&harness, "Übersicht");
    let title = harness.get_by_role(Role::Heading).rect();

    // The Overview row starts at the sidebar's left edge, the content area at its right edge.
    assert_eq!(title.left() - overview.left(), SIDEBAR_WIDTH + CONTENT_MARGIN.leftf());
}

#[test]
fn the_sidebar_has_its_own_background() {
    let (harness, _worker) = harness("de");

    let fill = oh3_ui::style::sidebar_fill(&harness.ctx.global_style().visuals);
    let overview = rect(&harness, "Übersicht");
    let backgrounds = filled(&harness, fill);

    assert!(
        backgrounds
            .iter()
            .any(|background| background.x_range() == overview.x_range()),
        "{backgrounds:?}, row {overview:?}"
    );
}
