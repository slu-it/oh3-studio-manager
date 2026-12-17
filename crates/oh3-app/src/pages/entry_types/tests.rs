//! View tests of the entry types tab, on the whole app with a fake store. The list's look (card, rows, buttons,
//! highlights, drag line) is tested through the Studios page, which shares it.

use crate::app::OH3App;
use crate::store::{CountOf, FakeWorker, Store, StoreCommand, StoreEvent};
use crate::test_support::{
    centre, click, click_content, content_button, content_buttons, drag, kind, press, shapes, test_harness, type_id,
};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::EntryType;
use oh3_core::TypePattern;
use rstest::rstest;

type AppHarness = Harness<'static, OH3App>;

/// The German app with `types` confirmed and the entry types tab open.
fn tab_with(types: Vec<EntryType>) -> (AppHarness, FakeWorker) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::EntryTypes(types));
    harness.run();
    click(&mut harness, "Einstellungen aufklappen");
    click(&mut harness, "Terminarten");
    // The Overview's calendar asked for its week's entries; tests count only the commands they cause.
    worker.commands();
    (harness, worker)
}

/// The tab with Ärger (1), Shooting (2, striped) and Umbau (3).
fn tab() -> (AppHarness, FakeWorker) {
    tab_with(vec![
        kind(1, "Ärger", TypePattern::Plain),
        kind(2, "Shooting", TypePattern::Stripes),
        kind(3, "Umbau", TypePattern::Plain),
    ])
}

/// The y of the row's label; a striped type's row is named "name, gestreift" for a screen reader.
fn row_y(harness: &AppHarness, name: &str) -> f32 {
    let striped = format!("{name}, gestreift");
    let node = harness
        .query_by_label(name)
        .unwrap_or_else(|| harness.get_by_label(&striped));
    node.rect().center().y
}

/// Whether a text `needle` is painted anywhere.
fn painted(harness: &AppHarness, needle: &str) -> bool {
    shapes(harness)
        .into_iter()
        .any(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == needle))
}

#[test]
fn the_rows_follow_the_confirmed_order() {
    let (harness, _worker) = tab_with(vec![
        kind(2, "Shooting", TypePattern::Stripes),
        kind(1, "Ärger", TypePattern::Plain),
    ]);

    assert!(row_y(&harness, "Shooting") < row_y(&harness, "Ärger"));
    let add = content_button(&harness, "Terminart hinzufügen").rect();
    assert!(row_y(&harness, "Ärger") < add.center().y, "add row last");
}

// Until the pattern picker (ADR 0015), every pattern but plain is labelled striped.
#[rstest]
#[case::stripes(TypePattern::Stripes)]
#[case::dots(TypePattern::Dots)]
fn only_a_type_with_a_pattern_has_the_small_striped_label(#[case] pattern: TypePattern) {
    let (harness, _worker) = tab_with(vec![
        kind(1, "Ärger", TypePattern::Plain),
        kind(2, "Shooting", pattern),
        kind(3, "Umbau", TypePattern::Plain),
    ]);

    let striped = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == "gestreift"))
        .count();
    assert_eq!(striped, 1);
    let label = harness.get_by_label("Shooting, gestreift").rect();
    let after = shapes(&harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(text) if text.galley.text() == "gestreift" => {
            Some(text.galley.rect.translate(text.pos.to_vec2()))
        }
        _ => None,
    });
    let after = after.unwrap();
    assert!(after.left() > label.left(), "{after:?} not after {label:?}");
    assert!(
        (after.center().y - label.center().y).abs() < 4.0,
        "{after:?} vs {label:?}"
    );
}

#[test]
fn the_empty_tab_has_a_hint_and_the_add_row() {
    let (harness, _worker) = tab_with(Vec::new());

    assert!(painted(&harness, "Noch keine Terminarten"));
    content_button(&harness, "Terminart hinzufügen");
}

#[test]
fn the_tab_is_in_english() {
    rust_i18n::set_locale("en");
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::EntryTypes(vec![kind(2, "Shooting", TypePattern::Stripes)]));
    harness.run();
    click(&mut harness, "Expand Configuration");
    click(&mut harness, "Entry types");

    assert!(painted(&harness, "striped"));
    for label in ["Add entry type", "Edit Shooting", "Delete Shooting", "Move Shooting"] {
        content_button(&harness, label);
    }
}

#[test]
fn clicking_a_rows_name_does_nothing() {
    let (mut harness, worker) = tab();

    harness.get_by_label("Ärger").click();
    harness.run();

    assert_eq!(worker.commands(), Vec::new());
    assert!(harness.query_by_label("Neue Terminart").is_none());
    assert!(harness.query_by_label("Terminart bearbeiten").is_none());
    assert!(content_buttons(&harness, "Ärger").is_empty(), "the name is no button");
}

#[test]
fn the_add_row_opens_the_new_sheet() {
    let (mut harness, _worker) = tab();

    click_content(&mut harness, "Terminart hinzufügen");

    harness.get_by_label("Neue Terminart");
}

#[test]
fn the_pencil_opens_the_edit_sheet_with_the_types_name_and_striping() {
    let (mut harness, _worker) = tab();

    click_content(&mut harness, "Shooting bearbeiten");

    harness.get_by_label("Terminart bearbeiten");
    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting")
    );
    let striped = harness.get_by_role_and_label(Role::CheckBox, "Gestreift darstellen");
    assert_eq!(
        egui_kittest::kittest::NodeT::accesskit_node(&striped).toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

#[test]
fn the_trash_asks_to_delete_the_type_and_sends_one_count_request() {
    let (mut harness, worker) = tab();

    click_content(&mut harness, "Shooting löschen");
    harness.run();

    harness.get_by_label("Terminart löschen?");
    harness.get_by_label("„Shooting“ wird endgültig gelöscht.");
    assert_eq!(
        worker.commands(),
        [StoreCommand::CountEntries(CountOf::Type(type_id(2)))]
    );
}

#[rstest]
#[case::none(0, "Kein Termin nutzt diese Terminart.")]
#[case::one(1, "1 Termin verliert seine Terminart.")]
#[case::many(7, "7 Termine verlieren ihre Terminart.")]
fn the_dialog_shows_the_count_once_it_arrives(#[case] n: u64, #[case] line: &str) {
    let (mut harness, worker) = tab();
    click_content(&mut harness, "Shooting löschen");
    for text in ["Kein Termin nutzt", "verliert seine", "verlieren ihre"] {
        assert!(
            harness.query_by_label_contains(text).is_none(),
            "{text} before the count"
        );
    }

    worker.emit(StoreEvent::EntryCount(CountOf::Type(type_id(2)), n));
    harness.run();

    harness.get_by_label(line);
}

#[test]
fn a_count_of_another_type_is_ignored() {
    let (mut harness, worker) = tab();
    click_content(&mut harness, "Shooting löschen");

    worker.emit(StoreEvent::EntryCount(CountOf::Type(type_id(1)), 7));
    harness.run();

    assert!(harness.query_by_label_contains("verlieren ihre").is_none());
}

#[test]
fn deleting_sends_delete_type() {
    let (mut harness, worker) = tab();
    click_content(&mut harness, "Shooting löschen");

    harness.get_by_role_and_label(Role::Button, "Löschen").click();
    harness.run();

    assert_eq!(
        worker.commands(),
        [
            StoreCommand::CountEntries(CountOf::Type(type_id(2))),
            StoreCommand::DeleteType(type_id(2))
        ]
    );
}

#[test]
fn dragging_a_grip_reorders_at_once_and_sends_reorder_types() {
    let (mut harness, worker) = tab();
    let from = centre(&harness, "Ärger verschieben");
    let below = content_button(&harness, "Umbau verschieben").rect();
    let to = egui::pos2(from.x, below.bottom() - 5.0);

    drag(&mut harness, from, to);

    assert_eq!(
        worker.commands(),
        [StoreCommand::ReorderTypes(vec![type_id(2), type_id(3), type_id(1)])]
    );
    let types: Vec<_> = harness.state().entry_types().iter().map(|kind| kind.id).collect();
    assert_eq!(types, [type_id(2), type_id(3), type_id(1)]);
    assert!(row_y(&harness, "Shooting") < row_y(&harness, "Umbau"));
    assert!(row_y(&harness, "Umbau") < row_y(&harness, "Ärger"));
}

#[test]
fn without_a_worker_the_old_order_comes_back_with_the_banner() {
    let (mut harness, worker) = tab();
    let before = harness.state().entry_types().to_vec();
    let from = centre(&harness, "Ärger verschieben");
    let below = content_button(&harness, "Umbau verschieben").rect();
    drop(worker);

    drag(&mut harness, from, egui::pos2(from.x, below.bottom() - 5.0));

    assert_eq!(harness.state().entry_types(), before);
    assert!(row_y(&harness, "Ärger") < row_y(&harness, "Shooting"));
    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
}

#[test]
fn escape_keeps_the_order() {
    let (mut harness, worker) = tab();
    let from = centre(&harness, "Ärger verschieben");
    crate::test_support::press_and_move(&mut harness, from, egui::pos2(from.x, from.y + 100.0));

    press(&mut harness, egui::Key::Escape);

    assert_eq!(worker.commands(), Vec::new());
}
