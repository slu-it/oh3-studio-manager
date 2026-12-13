//! The sidebar: Overview, Studios (one row per studio) and Configuration (one row per tab), as an accordion with at
//! most one submenu open (`docs/features/navigation.md`).

use egui::accesskit::Role;
use egui::{Id, Rect, Response, Sense, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2};
use egui_phosphor::regular::{CARET_DOWN, CARET_RIGHT};
use oh3_core::{ConfigTab, Navigation, Page, Section, Studio, StudioId};
use rust_i18n::t;

use crate::style::{BODY, MIN_TOUCH, ROW_HEIGHT, SUB_ROW_HEIGHT};

/// Gap between a row's highlight and the sidebar's edges (x) and the next row's highlight (y, each side).
const INSET: Vec2 = vec2(8.0, 2.0);
/// Corner radius of a row's highlight.
const CORNER: f32 = 8.0;
/// Space between the highlight's left edge and the text, and between the text and the chevron.
const TEXT_PADDING: f32 = 12.0;
/// How much further in submenu rows start.
const SUB_INDENT: f32 = 16.0;
/// Width of a chevron's hit area without the inset at the sidebar's edge; as tall as the row.
const CHEVRON_WIDTH: f32 = MIN_TOUCH + 4.0;
/// Gap around a chevron's hover highlight, inside its hit area.
const CHEVRON_GAP: f32 = 4.0;

/// The row the sidebar highlights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Overview,
    Studios,
    Studio(StudioId),
    Configuration,
    Tab(ConfigTab),
}

/// The row of the open page; the section's row while the submenu holding the page's row is collapsed.
fn highlighted(nav: &Navigation) -> Row {
    let open = nav.expanded();
    match nav.page() {
        Page::Overview => Row::Overview,
        Page::Studio(id) if open == Some(Section::Studios) => Row::Studio(id),
        Page::Studios | Page::Studio(_) => Row::Studios,
        Page::Configuration(tab) if open == Some(Section::Configuration) => Row::Tab(tab),
        Page::Configuration(_) => Row::Configuration,
    }
}

/// What a click in the sidebar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Go(Page),
    Toggle(Section),
}

/// Draws the sidebar (scrolling when taller than the window) and navigates on clicks.
pub(crate) fn show(ui: &mut Ui, nav: &mut Navigation, studios: &[Studio]) {
    let action = egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| rows(ui, nav, studios))
        .inner;
    if let Some(action) = action {
        match action {
            Action::Go(page) => nav.go(page),
            Action::Toggle(section) => nav.toggle(section),
        }
        // The rows above the clicked one were drawn with the old state.
        ui.ctx().request_repaint();
    }
}

/// Draws all rows as `nav` stands and returns what the user clicked.
fn rows(ui: &mut Ui, nav: &Navigation, studios: &[Studio]) -> Option<Action> {
    ui.spacing_mut().item_spacing.y = 0.0;
    let selected = highlighted(nav);
    let open = nav.expanded();
    let mut action = None;

    let overview = top_row(ui, "overview", &t!("nav.overview"), selected == Row::Overview, None);
    if overview.row {
        action = Some(Action::Go(Page::Overview));
    }

    let studios_open = open == Some(Section::Studios);
    let clicks = top_row(
        ui,
        "studios",
        &t!("nav.studios"),
        selected == Row::Studios,
        Some(studios_open),
    );
    action = clicks.action(Page::Studios, Section::Studios).or(action);
    if studios_open {
        for studio in studios {
            let id = ui.scope_id().with(("studio", studio.id));
            if sub_row(ui, id, studio.name.as_str(), selected == Row::Studio(studio.id)) {
                action = Some(Action::Go(Page::Studio(studio.id)));
            }
        }
    }

    let configuration_open = open == Some(Section::Configuration);
    let first_tab = Page::Configuration(ConfigTab::Display);
    let label = t!("nav.configuration");
    let clicks = top_row(
        ui,
        "configuration",
        &label,
        selected == Row::Configuration,
        Some(configuration_open),
    );
    action = clicks.action(first_tab, Section::Configuration).or(action);
    if configuration_open {
        // One row per tab; Display is the only one so far.
        let tab = ConfigTab::Display;
        let id = ui.scope_id().with(("tab", tab));
        if sub_row(ui, id, &t!("nav.display"), selected == Row::Tab(tab)) {
            action = Some(Action::Go(Page::Configuration(tab)));
        }
    }
    action
}

/// Which parts of a top-level row were clicked.
#[derive(Debug, Clone, Copy)]
struct Clicks {
    row: bool,
    chevron: bool,
}

impl Clicks {
    /// The row opens `page`, the chevron toggles `section`.
    fn action(self, page: Page, section: Section) -> Option<Action> {
        if self.chevron {
            Some(Action::Toggle(section))
        } else if self.row {
            Some(Action::Go(page))
        } else {
            None
        }
    }
}

/// A full-width top-level row; with `expanded` set, a chevron at its right end that has its own hit area.
fn top_row(ui: &mut Ui, key: &str, text: &str, selected: bool, expanded: Option<bool>) -> Clicks {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let id = ui.scope_id().with(key);
    let Some(expanded) = expanded else {
        return Clicks {
            row: row_button(ui, id, rect, rect.right(), text, 0.0, selected),
            chevron: false,
        };
    };
    let chevron_rect = Rect::from_min_max(pos2(rect.right() - INSET.x - CHEVRON_WIDTH, rect.top()), rect.max);
    let label_rect = Rect::from_min_max(rect.min, pos2(chevron_rect.left(), rect.bottom()));
    let row = row_button(ui, id, label_rect, rect.right(), text, 0.0, selected);
    let (icon, name) = chevron(expanded, text);
    let chevron = ui.interact(chevron_rect, id.with("chevron"), Sense::click());
    chevron.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name));
    if ui.is_rect_visible(chevron_rect) {
        let visuals = ui.style().interact_selectable(&chevron, selected);
        // Inside the row's highlight, which ends `INSET.x` before the sidebar's edge.
        let button = chevron_rect.with_max_x(rect.right() - INSET.x).shrink(CHEVRON_GAP);
        if chevron.hovered() || chevron.has_focus() {
            let hover = ui.style().interact(&chevron).weak_bg_fill;
            ui.painter().rect_filled(button, CORNER, hover);
        }
        let font = egui::FontId::proportional(BODY);
        ui.painter().text(
            button.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            font,
            visuals.text_color(),
        );
    }
    Clicks {
        row,
        chevron: chevron.clicked(),
    }
}

/// An indented submenu row as wide as the sidebar; returns whether it was clicked.
fn sub_row(ui: &mut Ui, id: Id, text: &str, selected: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), SUB_ROW_HEIGHT), Sense::hover());
    row_button(ui, id, rect, rect.right(), text, SUB_INDENT, selected)
}

/// The clickable part of a row (`hit`): reports itself as a button that is selected or not, highlights the whole row up
/// to `right` when selected or hovered, and shows `text` on one line, truncated with "…" before `hit`'s right end.
fn row_button(ui: &Ui, id: Id, hit: Rect, right: f32, text: &str, indent: f32, selected: bool) -> bool {
    let response: Response = ui.interact(hit, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, text));
    if ui.is_rect_visible(hit) {
        let visuals = ui.style().interact_selectable(&response, selected);
        let row = Rect::from_min_max(hit.min, pos2(right, hit.bottom()));
        if selected || response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(row.shrink2(INSET), CORNER, visuals.weak_bg_fill);
        }
        let left = hit.left() + INSET.x + TEXT_PADDING + indent;
        let width = (hit.right() - TEXT_PADDING - left).max(0.0);
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = hit.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(left, top), galley, visuals.text_color());
    }
    response.clicked()
}

/// The chevron's glyph and accessible name for the section labelled `section`: down and "collapse" while expanded.
fn chevron(expanded: bool, section: &str) -> (&'static str, String) {
    if expanded {
        (CARET_DOWN, t!("nav.collapse", name = section).into_owned())
    } else {
        (CARET_RIGHT, t!("nav.expand", name = section).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{OH3App, test_harness};
    use crate::store::{FakeWorker, Store, StoreEvent};
    use crate::style::{MIN_TOUCH, ROW_HEIGHT, SIDEBAR_WIDTH, SUB_ROW_HEIGHT};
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
    /// The app with the touch style as `main` applies it, and the studios A (1) and B (2) confirmed.
    fn harness(locale: &str) -> (Harness<'static, OH3App>, FakeWorker) {
        rust_i18n::set_locale(locale);
        let (store, worker) = Store::fake();
        let mut harness = test_harness(OH3App::with_store(store));
        worker.emit(StoreEvent::Studios(vec![studio(1, "A"), studio(2, "B")]));
        harness.run();
        (harness, worker)
    }

    fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
        harness.get_by_role_and_label(Role::Button, label).click();
        harness.run();
    }

    fn has_button(harness: &Harness<'static, OH3App>, label: &str) -> bool {
        harness.query_by_role_and_label(Role::Button, label).is_some()
    }

    fn toggled(harness: &Harness<'static, OH3App>, label: &str) -> Option<Toggled> {
        harness
            .get_by_role_and_label(Role::Button, label)
            .accesskit_node()
            .toggled()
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
        let (mut harness, worker) = harness("de");
        let long = "W".repeat(oh3_core::MAX_NAME_CHARS);
        worker.emit(StoreEvent::Studios(vec![studio(1, "A"), studio(2, &long)]));
        harness.run();
        click(&mut harness, "Studios");

        let overview = harness.get_by_role_and_label(Role::Button, "Übersicht").rect();
        let studio_row = harness.get_by_role_and_label(Role::Button, "A").rect();
        let long_row = harness.get_by_role_and_label(Role::Button, &long).rect();
        let chevron = harness.get_by_role_and_label(Role::Button, "Studios zuklappen").rect();

        assert!((overview.height() - ROW_HEIGHT).abs() < 0.5, "{overview:?}");
        // The Overview row spans the sidebar, less the 1-pt separator line (kittest insets the window by 8 pt).
        assert!((overview.width() - SIDEBAR_WIDTH).abs() <= 1.0, "{overview:?}");
        assert!((studio_row.height() - SUB_ROW_HEIGHT).abs() < 0.5, "{studio_row:?}");
        assert!((long_row.height() - SUB_ROW_HEIGHT).abs() < 0.5, "{long_row:?}");
        assert_eq!(long_row.right(), overview.right(), "{long_row:?}");
        assert!(
            chevron.width() >= MIN_TOUCH && chevron.height() >= MIN_TOUCH,
            "{chevron:?}"
        );
    }

    #[test]
    fn the_sidebar_scrolls_when_its_rows_are_taller_than_the_window() {
        let (mut harness, worker) = harness("de");
        let many: Vec<Studio> = (1..=30).map(|id| studio(id, &format!("S{id}"))).collect();
        worker.emit(StoreEvent::Studios(many));
        harness.run();
        click(&mut harness, "Studios");

        harness.get_by_role_and_label(Role::Button, "S30").scroll_to_me();
        harness.run();

        let last = harness.get_by_role_and_label(Role::Button, "S30").rect();
        assert!(last.bottom() <= 600.0, "{last:?}");
    }

    #[test]
    fn the_entries_are_english_with_locale_en() {
        let (harness, _worker) = harness("en");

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
    }
}
