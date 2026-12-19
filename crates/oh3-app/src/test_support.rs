//! Helpers the whole-app view tests share: the app harness and the queries and clicks that tell the sidebar from the
//! content area. The helpers that need no app (fixtures, painted-shape queries, common interactions) are in
//! `oh3_ui::test_support`.

use crate::app::OH3App;

use egui::Pos2;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_kittest::{Harness, Node};
use oh3_core::Studio;
use oh3_ui::store::{FakeWorker, Store, StoreEvent};
use oh3_ui::style::SIDEBAR_WIDTH;

#[path = "../tests/common/old_database.rs"]
pub(crate) mod old_database;

/// The buttons labelled `label` in the sidebar, the left `SIDEBAR_WIDTH` points of the window. The content area can
/// hold buttons of the same names (the Studios page lists the studios and has an add row), so a query over the
/// whole window cannot tell them apart. The Overview's row is also found by its bare name while unpaid bookings add
/// their count to it ("Übersicht, 3 offen").
pub(crate) fn sidebar_buttons<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Vec<Node<'h>> {
    let counted = matches!(label, "Übersicht" | "Overview");
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().x < SIDEBAR_WIDTH)
        .filter(|node| {
            let name = node.accesskit_node().label().unwrap_or_default();
            name == label || (counted && name.strip_prefix(label).is_some_and(|rest| rest.starts_with(", ")))
        })
        .collect()
}

/// The buttons labelled `label` in the content area, right of the sidebar.
pub(crate) fn content_buttons<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Vec<Node<'h>> {
    harness
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.rect().center().x >= SIDEBAR_WIDTH)
        .collect()
}

/// The one button labelled `label` in the sidebar.
pub(crate) fn sidebar_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Node<'h> {
    let mut found = sidebar_buttons(harness, label);
    assert_eq!(found.len(), 1, "sidebar buttons labelled {label}");
    found.remove(0)
}

/// The `index`th button labelled `label` in the content area, for labels that occur more than once ("System" is on
/// the language and on the theme control); panics naming the missing button.
pub(crate) fn nth_content_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str, index: usize) -> Node<'h> {
    let mut found = content_buttons(harness, label);
    assert!(
        index < found.len(),
        "no button {label} #{index} in the content area ({} found)",
        found.len()
    );
    found.remove(index)
}

/// The one button labelled `label` in the content area.
pub(crate) fn content_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Node<'h> {
    let mut found = content_buttons(harness, label);
    assert_eq!(found.len(), 1, "content buttons labelled {label}");
    found.remove(0)
}

/// A view-test harness on `app` (800 × 600 points), styled the way `main` styles the window.
pub(crate) fn test_harness(app: OH3App) -> Harness<'static, OH3App> {
    Harness::builder()
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app)
}

/// The default settings with the Overview in the Week view, as most tests were written for it.
pub(crate) fn week_settings() -> oh3_ui::settings::Settings {
    let mut settings = oh3_ui::settings::Settings::default();
    settings.overview.mode = oh3_core::CalendarMode::Week;
    settings
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with the touch style as `main` applies it, and `studios` confirmed.
pub(crate) fn harness_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store).with_settings(week_settings(), oh3_core::Language::German);
    let mut harness = test_harness(app);
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    // The Overview's calendar asked for its week's entries; tests count only the commands they cause.
    worker.commands();
    (harness, worker)
}
/// Clicks the sidebar's button labelled `label`, then runs a frame.
pub(crate) fn click_sidebar(harness: &mut Harness<'static, OH3App>, label: &str) {
    sidebar_button(harness, label).click();
    harness.run();
}

/// Clicks the content area's button labelled `label`, then runs a frame.
pub(crate) fn click_content(harness: &mut Harness<'static, OH3App>, label: &str) {
    content_button(harness, label).click();
    harness.run();
}

/// Clicks the button labelled `label`: the sidebar's when there is exactly one, else the only one in the window.
pub(crate) fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    let mut sidebar = sidebar_buttons(harness, label);
    if sidebar.len() == 1 {
        sidebar.remove(0).click();
    } else {
        harness.get_by_role_and_label(Role::Button, label).click();
    }
    harness.run();
}
/// Flips the Overview's filter chip of each of `studios`.
pub(crate) fn flip_chips(harness: &mut Harness<'static, OH3App>, studios: &[&str]) {
    for studio in studios {
        harness.get_by_role_and_label(Role::CheckBox, studio).click();
        harness.run();
    }
}

/// The studios the Overview's filter shows, left to right.
pub(crate) fn shown_studios(harness: &Harness<'static, OH3App>) -> Vec<String> {
    let mut chips: Vec<(f32, String)> = harness
        .query_all_by_role(Role::CheckBox)
        .filter(|chip| chip.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .map(|chip| (chip.rect().left(), chip.accesskit_node().label().unwrap_or_default()))
        .collect();
    chips.sort_by(|a, b| a.0.total_cmp(&b.0));
    chips.into_iter().map(|(_, name)| name).collect()
}

/// The centre of the content button labelled `label`.
pub(crate) fn centre(harness: &Harness<'static, OH3App>, label: &str) -> Pos2 {
    content_button(harness, label).rect().center()
}
