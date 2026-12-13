//! View tests of the Studios page, on the whole app.

use crate::app::{OH3App, test_harness};
use crate::store::{FakeWorker, Store, StoreEvent};
use crate::style::SIDEBAR_WIDTH;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{Studio, StudioId, StudioName};

fn studio(id: i64, name: &str) -> Studio {
    Studio {
        id: StudioId(id),
        name: StudioName::parse(name).unwrap(),
    }
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with `studios` confirmed and the Studios page open.
fn page_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    sidebar_button(&harness, "Studios").click();
    harness.run();
    (harness, worker)
}

/// The German page with studios A (1) and B (2) in that order.
fn page() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B")])
}

/// The buttons labelled `label` in the content area; the sidebar (the left `SIDEBAR_WIDTH` points) shows the same
/// studio names and the same add row.
fn content_buttons<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> Vec<egui_kittest::Node<'h>> {
    harness
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.rect().center().x >= SIDEBAR_WIDTH)
        .collect()
}

fn content_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> egui_kittest::Node<'h> {
    let mut found = content_buttons(harness, label);
    assert_eq!(found.len(), 1, "content buttons labelled {label}");
    found.remove(0)
}

fn sidebar_button<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> egui_kittest::Node<'h> {
    let mut found: Vec<_> = harness
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.rect().center().x < SIDEBAR_WIDTH)
        .collect();
    assert_eq!(found.len(), 1, "sidebar buttons labelled {label}");
    found.remove(0)
}

fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    content_button(harness, label).click();
    harness.run();
}

/// The page's title (the only heading in the window).
fn heading(harness: &Harness<'static, OH3App>) -> String {
    harness
        .get_by_role(Role::Heading)
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

fn has(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

#[test]
fn the_rows_follow_the_confirmed_order() {
    let (harness, _worker) = page_with("de", vec![studio(2, "B"), studio(1, "A")]);

    let b = content_button(&harness, "B").rect();
    let a = content_button(&harness, "A").rect();
    assert!(b.bottom() <= a.top() + 0.5, "{b:?} not above {a:?}");
}

#[test]
fn clicking_a_rows_name_opens_the_studio() {
    let (mut harness, _worker) = page();

    click(&mut harness, "B");

    assert_eq!(heading(&harness), "B");
}

#[test]
fn enter_on_the_focused_row_opens_the_studio() {
    let (mut harness, _worker) = page();
    content_button(&harness, "B").focus();
    harness.run();

    harness.key_press(egui::Key::Enter);
    harness.run();

    assert_eq!(heading(&harness), "B");
}

#[test]
fn the_pencil_opens_the_edit_sheet_of_its_studio_and_stays() {
    let (mut harness, _worker) = page();

    click(&mut harness, "B bearbeiten");

    harness.get_by_label("Studio bearbeiten");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("B"));
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_trash_asks_to_delete_its_studio_and_stays() {
    let (mut harness, _worker) = page();

    click(&mut harness, "B löschen");

    harness.get_by_label("Studio löschen?");
    harness.get_by_label_contains("„B“ wird endgültig gelöscht");
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn the_add_row_opens_the_new_sheet_and_stays() {
    let (mut harness, _worker) = page();

    click(&mut harness, "Studio hinzufügen");

    assert!(has(&harness, "Neues Studio"));
    assert_eq!(heading(&harness), "Studios");
}
