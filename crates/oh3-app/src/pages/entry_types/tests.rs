//! View tests of the entry types tab, on the whole app with a fake store. The list's look (card, rows, buttons,
//! highlights, drag line) is tested through the Studios page, which shares it.

use crate::app::OH3App;
use crate::test_support::{centre, click, click_content, content_button, content_buttons, test_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::EntryType;
use oh3_core::TypePattern;
use oh3_ui::store::{CountOf, FakeWorker, Store, StoreCommand, StoreEvent};
use oh3_ui::test_support::{drag, kind, press, shapes, type_id};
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
    click(&mut harness, "Eintragsarten");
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

/// The y of the row's label; a patterned type's row is named "name, pattern" for a screen reader.
fn row_y(harness: &AppHarness, name: &str) -> f32 {
    let patterned = format!("{name}, Streifen");
    let node = harness
        .query_by_label(name)
        .unwrap_or_else(|| harness.get_by_label(&patterned));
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
    let add = content_button(&harness, "Eintragsart hinzufügen").rect();
    assert!(row_y(&harness, "Ärger") < add.center().y, "add row last");
}

#[rstest]
#[case::stripes(TypePattern::Stripes, "Streifen")]
#[case::reverse(TypePattern::ReverseStripes, "Gegenstreifen")]
#[case::dots(TypePattern::Dots, "Punkte")]
#[case::wide(TypePattern::WideStripes, "Breite Streifen")]
fn a_patterned_types_row_is_named_with_its_pattern_and_a_plain_ones_without(
    #[case] pattern: TypePattern,
    #[case] name: &str,
) {
    let (harness, _worker) = tab_with(vec![kind(1, "Ärger", TypePattern::Plain), kind(2, "Shooting", pattern)]);

    harness.get_by_label(&format!("Shooting, {name}"));
    harness.get_by_label("Ärger");
    assert!(harness.query_by_label("Ärger, Ohne").is_none());
}

/// `kind`, binding a team member.
fn flagged(n: u128, name: &str, pattern: TypePattern) -> EntryType {
    EntryType {
        staffing: oh3_core::StaffingRole::Binds,
        ..kind(n, name, pattern)
    }
}

/// `kind`, only blocking time.
fn marking(n: u128, name: &str, pattern: TypePattern) -> EntryType {
    EntryType {
        staffing: oh3_core::StaffingRole::Marker,
        ..kind(n, name, pattern)
    }
}

#[rstest]
#[case::plain_and_flagged(flagged(1, "Shooting", TypePattern::Plain), "Shooting, bindet eine Person")]
#[case::patterned_and_flagged(flagged(1, "Shooting", TypePattern::Dots), "Shooting, Punkte, bindet eine Person")]
#[case::patterned_only(kind(1, "Shooting", TypePattern::Dots), "Shooting, Punkte")]
#[case::neither(kind(1, "Shooting", TypePattern::Plain), "Shooting")]
#[case::a_marker(marking(1, "Shooting", TypePattern::Plain), "Shooting, nur Markierung")]
#[case::a_patterned_marker(marking(1, "Shooting", TypePattern::Dots), "Shooting, Punkte, nur Markierung")]
fn a_rows_name_ends_with_its_pattern_and_its_planning_role(#[case] row: EntryType, #[case] name: &str) {
    let (harness, _worker) = tab_with(vec![row]);

    assert!(harness.query_by_label(name).is_some(), "no row named {name:?}");
}

/// The painted texts `needle`: where and in which colour.
fn painted_texts(harness: &AppHarness, needle: &str) -> Vec<(egui::Rect, egui::Color32)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == needle => {
                let color = text.galley.job.sections[0].format.color;
                let color = if color == egui::Color32::PLACEHOLDER {
                    text.fallback_color
                } else {
                    color
                };
                Some((text.galley.rect.translate(text.pos.to_vec2()), color))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn only_a_row_that_needs_a_person_paints_the_user_icon() {
    let (harness, _worker) = tab_with(vec![
        kind(1, "Ärger", TypePattern::Plain),
        flagged(2, "Shooting", TypePattern::Plain),
        marking(3, "Sperre", TypePattern::Plain),
    ]);

    let icons = painted_texts(&harness, egui_phosphor::regular::USER);
    assert_eq!(icons.len(), 1, "{icons:?}");
    let name = harness.get_by_label("Shooting, bindet eine Person").rect();
    assert_eq!(icons[0].0.center().y, name.center().y, "in the flagged row");
}

#[test]
fn only_a_marker_row_paints_the_flag_icon() {
    let (harness, _worker) = tab_with(vec![
        kind(1, "Ärger", TypePattern::Plain),
        flagged(2, "Shooting", TypePattern::Plain),
        marking(3, "Sperre", TypePattern::Plain),
    ]);

    let icons = painted_texts(&harness, egui_phosphor::regular::FLAG);
    assert_eq!(icons.len(), 1, "{icons:?}");
    let name = harness.get_by_label("Sperre, nur Markierung").rect();
    assert_eq!(icons[0].0.center().y, name.center().y, "in the marker row");
}

#[rstest]
#[case::stripes(TypePattern::Stripes, "Streifen")]
#[case::dots(TypePattern::Dots, "Punkte")]
fn a_row_paints_the_types_name_and_nothing_after_it_not_even_the_pattern_name(
    #[case] pattern: TypePattern,
    #[case] pattern_name: &str,
) {
    let (harness, _worker) = tab_with(vec![kind(2, "Shooting", pattern)]);

    assert!(painted(&harness, "Shooting"), "the name");
    assert!(!painted(&harness, pattern_name), "pattern name painted");
    assert!(!painted(&harness, "gestreift"), "old label painted");
}

/// The painted filled rects of `size` (the list's swatches), with their corner radius, top to bottom.
fn swatches(harness: &AppHarness) -> Vec<(egui::Rect, u8)> {
    let mut found: Vec<(egui::Rect, u8)> = oh3_ui::test_support::filled(harness, oh3_ui::type_patterns::grey(true))
        .into_iter()
        .filter(|(rect, _)| rect.size() == egui::vec2(28.0, 18.0))
        .map(|(rect, corner)| (rect, corner.nw))
        .collect();
    found.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    found
}

#[test]
fn every_row_has_a_28_by_18_grey_swatch_with_corner_3_before_its_label_and_the_add_rows_text_aligned() {
    let (harness, _worker) = tab();

    let swatches = swatches(&harness);

    assert_eq!(swatches.len(), 3);
    let rows = ["Ärger", "Shooting, Streifen", "Umbau"].map(|name| harness.get_by_label(name).rect());
    for ((swatch, corner), row) in swatches.iter().zip(rows) {
        assert_eq!(*corner, 3);
        assert_eq!(swatch.center().y, row.center().y, "{swatch:?} in {row:?}");
        // The slot starts at the text indent; the swatch fills the 28-point slot.
        assert_eq!(swatch.left(), row.left() + 16.0);
    }
    let texts = |needle: &str| -> f32 {
        shapes(&harness)
            .into_iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(text) if text.galley.text() == needle => Some(text.pos.x),
                _ => None,
            })
            .unwrap()
    };
    // The label starts 8 points after the swatch, and so does the add row's text.
    assert_eq!(texts("Ärger"), swatches[0].0.right() + 8.0);
    assert_eq!(texts("Umbau"), texts("Eintragsart hinzufügen"));
    assert_eq!(texts("Shooting"), texts("Ärger"));
}

#[test]
fn the_stripes_of_a_stripes_type_lie_inside_its_swatch() {
    let (harness, _worker) = tab();
    let grey = oh3_ui::type_patterns::grey(true);
    let color = oh3_ui::type_patterns::color(grey, oh3_ui::studio_colors::contrast_mark(grey));
    let swatch = swatches(&harness)[1].0;

    let lines: Vec<_> = harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| matches!(&clipped.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == color))
        .map(|clipped| clipped.clip_rect)
        .collect();

    assert_ne!(lines, []);
    assert!(
        lines.iter().all(|clip| swatch.contains_rect(*clip)),
        "{lines:?} not in {swatch:?}"
    );
}

#[test]
fn the_dragged_rows_swatch_is_dimmed() {
    let (mut harness, _worker) = tab();
    let grip = centre(&harness, "Shooting verschieben");
    let to = egui::pos2(grip.x, grip.y - 70.0);
    let grey = oh3_ui::type_patterns::grey(true);

    oh3_ui::test_support::press_and_move(&mut harness, grip, to);

    let dimmed = oh3_ui::test_support::filled(&harness, grey.gamma_multiply(0.5));
    let normal = oh3_ui::test_support::filled(&harness, grey);
    let sized = |found: Vec<(egui::Rect, egui::CornerRadius)>| {
        found
            .into_iter()
            .filter(|(rect, _)| rect.size() == egui::vec2(28.0, 18.0))
            .count()
    };
    assert_eq!((sized(dimmed), sized(normal)), (1, 2));
}

#[test]
fn the_empty_tab_has_a_hint_and_the_add_row() {
    let (harness, _worker) = tab_with(Vec::new());

    assert!(painted(&harness, "Noch keine Eintragsarten"));
    content_button(&harness, "Eintragsart hinzufügen");
}

#[test]
fn the_tab_is_in_english() {
    rust_i18n::set_locale("en");
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::EntryTypes(vec![
        kind(2, "Shooting", TypePattern::Stripes),
        marking(4, "Closed", TypePattern::Plain),
        flagged(5, "Shoot", TypePattern::Plain),
    ]));
    harness.run();
    click(&mut harness, "Expand Configuration");
    click(&mut harness, "Entry types");

    harness.get_by_label("Shooting, Stripes");
    harness.get_by_label("Closed, marker only");
    harness.get_by_label("Shoot, needs a team member");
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
    assert!(harness.query_by_label("Neue Eintragsart").is_none());
    assert!(harness.query_by_label("Eintragsart bearbeiten").is_none());
    assert!(content_buttons(&harness, "Ärger").is_empty(), "the name is no button");
}

#[test]
fn the_add_row_opens_the_new_sheet() {
    let (mut harness, _worker) = tab();

    click_content(&mut harness, "Eintragsart hinzufügen");

    harness.get_by_label("Neue Eintragsart");
}

#[test]
fn the_pencil_opens_the_edit_sheet_with_the_types_name_and_pattern() {
    let (mut harness, _worker) = tab();

    click_content(&mut harness, "Shooting bearbeiten");

    harness.get_by_label("Eintragsart bearbeiten");
    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting")
    );
    let stripes = harness.get_by_role_and_label(Role::RadioButton, "Streifen");
    assert_eq!(
        egui_kittest::kittest::NodeT::accesskit_node(&stripes).toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

#[test]
fn the_trash_asks_to_delete_the_type_and_sends_one_count_request() {
    let (mut harness, worker) = tab();

    click_content(&mut harness, "Shooting löschen");
    harness.run();

    harness.get_by_label("Eintragsart löschen?");
    harness.get_by_label("„Shooting“ wird endgültig gelöscht.");
    assert_eq!(
        worker.commands(),
        [StoreCommand::CountEntries(CountOf::Type(type_id(2)))]
    );
}

#[rstest]
#[case::none(0, "Kein Kalendereintrag nutzt diese Eintragsart.")]
#[case::one(1, "1 Kalendereintrag verliert seine Eintragsart.")]
#[case::many(7, "7 Kalendereinträge verlieren ihre Eintragsart.")]
fn the_dialog_shows_the_count_once_it_arrives(#[case] n: u64, #[case] line: &str) {
    let (mut harness, worker) = tab();
    click_content(&mut harness, "Shooting löschen");
    for text in ["Kein Kalendereintrag nutzt", "verliert seine", "verlieren ihre"] {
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
    oh3_ui::test_support::press_and_move(&mut harness, from, egui::pos2(from.x, from.y + 100.0));

    press(&mut harness, egui::Key::Escape);

    assert_eq!(worker.commands(), Vec::new());
}
