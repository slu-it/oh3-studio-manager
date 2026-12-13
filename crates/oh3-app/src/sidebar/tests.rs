//! Unit tests of the sidebar's logic and view tests of the sidebar with the pages, on the whole app.

use super::*;
use crate::app::{OH3App, sidebar_button, sidebar_buttons, test_harness};
use crate::store::{FakeWorker, Store, StoreEvent};
use crate::style::{CONTENT_MARGIN, ICON_HIGHLIGHT_GAP, ROW_HEIGHT, SIDEBAR_WIDTH, SUB_ROW_HEIGHT};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::StudioName;
use rstest::rstest;

#[rstest]
#[case::collapsed(false, CARET_RIGHT, "Studios aufklappen")]
#[case::expanded(true, CARET_DOWN, "Studios zuklappen")]
fn the_chevron_points_down_while_expanded(#[case] expanded: bool, #[case] icon: &str, #[case] name: &str) {
    rust_i18n::set_locale("de");

    assert_eq!(chevron(expanded, "Studios"), (icon, name.to_owned()));
}

#[rstest]
#[case::overview(Page::Overview, None, Row::Overview)]
#[case::overview_with_studios_open(Page::Overview, Some(Section::Studios), Row::Overview)]
#[case::studios(Page::Studios, Some(Section::Studios), Row::Studios)]
#[case::studios_collapsed(Page::Studios, None, Row::Studios)]
#[case::studio(Page::Studio(StudioId(3)), Some(Section::Studios), Row::Studio(StudioId(3)))]
#[case::studio_collapsed(Page::Studio(StudioId(3)), None, Row::Studios)]
#[case::studio_other_open(Page::Studio(StudioId(3)), Some(Section::Configuration), Row::Studios)]
#[case::tab(
    Page::Configuration(ConfigTab::Display),
    Some(Section::Configuration),
    Row::Tab(ConfigTab::Display)
)]
#[case::tab_collapsed(Page::Configuration(ConfigTab::Display), None, Row::Configuration)]
#[case::tab_other_open(Page::Configuration(ConfigTab::Display), Some(Section::Studios), Row::Configuration)]
fn the_open_pages_row_is_highlighted_or_its_section_while_collapsed(
    #[case] page: Page,
    #[case] expanded: Option<Section>,
    #[case] row: Row,
) {
    let mut nav = Navigation::default();
    nav.go(page);
    if nav.expanded() != expanded {
        nav.toggle(expanded.or(nav.expanded()).unwrap());
    }
    assert_eq!(nav.expanded(), expanded, "setup");

    assert_eq!(highlighted(&nav), row);
}

fn studio(id: i64, name: &str) -> Studio {
    Studio {
        id: StudioId(id),
        name: StudioName::parse(name).unwrap(),
    }
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with the touch style as `main` applies it, and `studios` confirmed.
fn harness_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    (harness, worker)
}

/// [`harness_with`] the studios A (1) and B (2).
fn harness(locale: &str) -> (Harness<'static, OH3App>, FakeWorker) {
    harness_with(locale, vec![studio(1, "A"), studio(2, "B")])
}

/// The German app with `studios` confirmed and the Studios page open, so its submenu shows them.
fn studios_open(studios: Vec<Studio>) -> Harness<'static, OH3App> {
    let (mut harness, _worker) = harness_with("de", studios);
    click(&mut harness, "Studios");
    harness
}

/// A studio named A (1) and one with the longest name allowed (2), and that name.
fn a_and_long() -> (Vec<Studio>, String) {
    let long = "W".repeat(oh3_core::MAX_NAME_CHARS);
    (vec![studio(1, "A"), studio(2, &long)], long)
}

fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    sidebar_button(harness, label).click();
    harness.run();
}

fn has_button(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    !sidebar_buttons(harness, label).is_empty()
}

fn toggled(harness: &Harness<'static, OH3App>, label: &str) -> Option<Toggled> {
    sidebar_button(harness, label).accesskit_node().toggled()
}

/// The page's title (the only heading in the window).
fn title(harness: &Harness<'static, OH3App>) -> String {
    harness
        .get_by_role(Role::Heading)
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

#[test]
fn startup_shows_the_overview_and_three_collapsed_entries() {
    let (harness, _worker) = harness("de");

    assert_eq!(title(&harness), "Übersicht");
    for label in ["Übersicht", "Studios", "Einstellungen"] {
        assert!(has_button(&harness, label), "{label}");
    }
    assert!(!has_button(&harness, "A"));
    assert!(!has_button(&harness, "Darstellung"));
    assert!(!has_button(&harness, "Übersicht aufklappen"), "Overview has no chevron");
}

#[test]
fn a_section_label_opens_its_page_and_only_its_submenu() {
    let (mut harness, _worker) = harness("de");

    click(&mut harness, "Studios");
    assert_eq!(title(&harness), "Studios");
    assert!(has_button(&harness, "A") && has_button(&harness, "B"));

    click(&mut harness, "Einstellungen");
    assert_eq!(title(&harness), "Einstellungen");
    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Darstellung"));
}

#[test]
fn the_overview_collapses_the_open_submenu() {
    let (mut harness, _worker) = harness("de");
    click(&mut harness, "Studios");

    click(&mut harness, "Übersicht");

    assert_eq!(title(&harness), "Übersicht");
    assert!(!has_button(&harness, "A"));
}

#[test]
fn the_chevron_toggles_its_submenu_without_navigating() {
    let (mut harness, _worker) = harness("de");
    click(&mut harness, "Studios");

    click(&mut harness, "Einstellungen aufklappen");
    assert!(has_button(&harness, "Darstellung"));
    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Studios aufklappen"));
    assert_eq!(title(&harness), "Studios");

    click(&mut harness, "Einstellungen zuklappen");
    assert!(!has_button(&harness, "Darstellung"));
    assert_eq!(title(&harness), "Studios");
}

#[test]
fn studio_rows_follow_the_confirmed_order() {
    let harness = studios_open(vec![studio(2, "B"), studio(1, "A")]);

    let (b, a) = (rect(&harness, "B"), rect(&harness, "A"));
    assert!(b.bottom() <= a.top(), "B {b:?} not above A {a:?}");
}

/// Gives the button labelled `label` keyboard focus and presses `key`.
fn press_on(harness: &mut Harness<'static, OH3App>, label: &str, key: egui::Key) {
    sidebar_button(harness, label).focus();
    harness.run();
    harness.key_press(key);
    harness.run();
}

#[rstest]
#[case::enter(egui::Key::Enter)]
#[case::space(egui::Key::Space)]
fn the_focused_row_and_chevron_react_to_the_key(#[case] key: egui::Key) {
    let (mut harness, _worker) = harness("de");

    press_on(&mut harness, "Studios", key);
    assert_eq!(title(&harness), "Studios");

    press_on(&mut harness, "Einstellungen aufklappen", key);
    assert!(has_button(&harness, "Darstellung"));
}

#[test]
fn a_studio_row_opens_its_detail_page_and_is_the_only_selected_row() {
    let (mut harness, _worker) = harness("de");
    click(&mut harness, "Studios");

    click(&mut harness, "B");

    assert_eq!(title(&harness), "B");
    assert_eq!(
        ["Übersicht", "Studios", "A", "B", "Einstellungen"].map(|label| toggled(&harness, label)),
        [false, false, false, true, false].map(|on| Some(if on { Toggled::True } else { Toggled::False }))
    );
}

#[test]
fn the_display_row_opens_the_configuration_page_and_is_selected() {
    let (mut harness, _worker) = harness("de");
    click(&mut harness, "Einstellungen aufklappen");

    click(&mut harness, "Darstellung");

    assert_eq!(title(&harness), "Einstellungen");
    assert_eq!(toggled(&harness, "Darstellung"), Some(Toggled::True));
    assert_eq!(toggled(&harness, "Einstellungen"), Some(Toggled::False));
}

#[test]
fn a_list_without_the_open_studio_opens_the_studios_page() {
    let (mut harness, worker) = harness("de");
    click(&mut harness, "Studios");
    click(&mut harness, "B");

    worker.emit(StoreEvent::Studios(vec![studio(1, "A")]));
    harness.run();

    assert_eq!(title(&harness), "Studios");
    assert!(!has_button(&harness, "B"));
}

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

/// Every shape painted in the last frame, nested shape lists flattened.
fn shapes(harness: &Harness<'static, OH3App>) -> Vec<egui::Shape> {
    fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| flatten(shape, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

/// The rects painted filled with `fill` in the last frame.
fn filled(harness: &Harness<'static, OH3App>, fill: egui::Color32) -> Vec<Rect> {
    let rects = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
        _ => None,
    });
    rects.collect()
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

fn rect(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    sidebar_button(harness, label).rect()
}

#[test]
fn row_text_is_inset_centred_and_truncated_before_the_rows_end() {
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
    assert_eq!(a_text.left(), a.left() + HIGHLIGHT_INSET.x + TEXT_PADDING + SUB_INDENT);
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

#[test]
fn the_selected_and_the_hovered_row_are_filled() {
    let (mut harness, _worker) = harness("de");
    click(&mut harness, "Studios");
    click(&mut harness, "B");

    harness.get_by_role_and_label(Role::Button, "A").hover();
    harness.run();

    let visuals = harness.ctx.global_style().visuals.clone();
    assert_eq!(
        filled(&harness, visuals.selection.bg_fill),
        [rect(&harness, "B").shrink2(HIGHLIGHT_INSET)]
    );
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

    let fill = crate::style::sidebar_fill(&harness.ctx.global_style().visuals);
    let overview = rect(&harness, "Übersicht");
    let backgrounds = filled(&harness, fill);

    assert!(
        backgrounds
            .iter()
            .any(|background| background.x_range() == overview.x_range()),
        "{backgrounds:?}, row {overview:?}"
    );
}

#[test]
fn the_entries_are_english_with_locale_en() {
    let (mut harness, _worker) = harness("en");

    for label in [
        "Overview",
        "Studios",
        "Configuration",
        "Expand Studios",
        "Expand Configuration",
    ] {
        assert!(has_button(&harness, label), "{label}");
    }
    assert_eq!(title(&harness), "Overview");

    click(&mut harness, "Studios");
    assert!(has_button(&harness, "Collapse Studios"));
}
