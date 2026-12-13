//! View tests of adding, renaming and deleting studios and of the error banner, on the whole app.

use super::*;
use crate::store::{FailureKind, FakeWorker, StoreEvent};
use crate::style::{MIN_TOUCH, SIDEBAR_WIDTH, SUB_ROW_HEIGHT};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{Page, StudioId, StudioName};

fn name(text: &str) -> StudioName {
    StudioName::parse(text).unwrap()
}

fn studio(id: i64, text: &str) -> Studio {
    Studio {
        id: StudioId(id),
        name: name(text),
    }
}

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
/// The app with `studios` confirmed.
fn harness_with(locale: &str, studios: Vec<Studio>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Studios(studios));
    harness.run();
    (harness, worker)
}

/// The German app with studios A (1) and B (2); the Studios submenu is open and studio A's page shown.
fn on_studio_a() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = harness_with("de", vec![studio(1, "A"), studio(2, "B")]);
    click(&mut harness, "Studios");
    click(&mut harness, "A");
    (harness, worker)
}

/// Clicks the button labelled `label`: the sidebar's when there is one, else the only one.
fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    sidebar_or_content(harness, label).click();
    harness.run();
}

fn sidebar_or_content<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> egui_kittest::Node<'h> {
    let mut sidebar = sidebar_buttons(harness, label);
    if sidebar.len() == 1 {
        sidebar.remove(0)
    } else {
        harness.get_by_role_and_label(Role::Button, label)
    }
}

fn has(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

fn press(harness: &mut Harness<'static, OH3App>, key: egui::Key) {
    harness.key_press(key);
    harness.run();
}

fn type_text(harness: &mut Harness<'static, OH3App>, text: &str) {
    harness.get_by_role(Role::TextInput).type_text(text);
    harness.run();
}

fn heading(harness: &Harness<'static, OH3App>) -> String {
    harness
        .get_by_role(Role::Heading)
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

// The "Add studio" row in the sidebar.

#[test]
fn the_add_row_follows_the_last_studio_in_the_open_submenu() {
    let (mut harness, _worker) = harness_with("de", vec![studio(1, "A"), studio(2, "B")]);
    assert!(!has(&harness, "Studio hinzufügen"), "collapsed");

    click(&mut harness, "Studios");

    let b = sidebar_button(&harness, "B").rect();
    let add = sidebar_button(&harness, "Studio hinzufügen").rect();
    assert!(add.top() >= b.bottom() - 0.5, "{add:?} not below {b:?}");
    assert!(add.center().x < SIDEBAR_WIDTH, "in the sidebar");
    assert_eq!(add.height(), SUB_ROW_HEIGHT);
}

#[test]
fn the_add_row_is_there_without_studios_too() {
    let (mut harness, _worker) = harness_with("de", Vec::new());

    click(&mut harness, "Studios");

    sidebar_button(&harness, "Studio hinzufügen");
}

#[test]
fn the_add_row_is_in_the_accent_colour_with_a_plus() {
    let (mut harness, _worker) = harness_with("de", Vec::new());
    click(&mut harness, "Studios");
    let accent = egui::Visuals::dark().hyperlink_color;

    let painted = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| has_text(&clipped.shape, accent));

    assert!(painted, "no text with {accent:?}");
}

fn has_text(shape: &egui::Shape, color: egui::Color32) -> bool {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_text(shape, color)),
        egui::Shape::Text(text) => {
            text.galley.text().contains(egui_phosphor::regular::PLUS) && text.fallback_color == color
        }
        _ => false,
    }
}

/// The painted text containing `needle`: its galley and the rect it was painted in.
fn painted(harness: &Harness<'static, OH3App>, needle: &str) -> egui::Rect {
    fn find(shape: &egui::Shape, needle: &str) -> Option<egui::Rect> {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, needle)),
            egui::Shape::Text(text) if text.galley.text().contains(needle) => {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        }
    }
    let found = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, needle));
    found.expect("text painted")
}

#[test]
fn the_add_rows_text_is_indented_like_a_studio_and_centred_in_the_row() {
    let (mut harness, _worker) = harness_with("de", vec![studio(1, "A")]);
    click(&mut harness, "Studios");

    let row = sidebar_button(&harness, "Studio hinzufügen").rect();
    let text = painted(&harness, "Studio hinzufügen");
    let studio_text = painted(&harness, "A");

    assert_eq!(text.left(), studio_text.left(), "indent");
    assert!((text.center().y - row.center().y).abs() < 1.0, "{text:?} in {row:?}");
}

#[test]
fn the_add_row_highlights_on_hover() {
    let (mut harness, _worker) = harness_with("de", Vec::new());
    click(&mut harness, "Studios");
    let hover = egui::Visuals::dark().widgets.hovered.weak_bg_fill;
    let highlighted = |harness: &Harness<'static, OH3App>| {
        harness
            .output()
            .shapes
            .iter()
            .any(|clipped| has_fill(&clipped.shape, hover))
    };
    harness.remove_cursor();
    harness.run();
    assert!(!highlighted(&harness), "highlighted unhovered");

    sidebar_button(&harness, "Studio hinzufügen").hover();
    harness.run();

    assert!(highlighted(&harness), "not highlighted");
}

fn has_fill(shape: &egui::Shape, fill: egui::Color32) -> bool {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_fill(shape, fill)),
        egui::Shape::Rect(rect) => rect.fill == fill,
        _ => false,
    }
}

#[test]
fn clicking_the_add_row_opens_the_new_studio_sheet_and_keeps_the_page() {
    let (mut harness, _worker) = on_studio_a();

    click(&mut harness, "Studio hinzufügen");

    harness.get_by_label("Neues Studio");
    assert_eq!(harness.state().navigation.page(), Page::Studio(StudioId(1)));
}

#[test]
fn the_add_row_is_never_selected() {
    let (mut harness, _worker) = harness_with("de", Vec::new());

    click(&mut harness, "Studios");

    let add = sidebar_button(&harness, "Studio hinzufügen");
    assert_eq!(add.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
}

#[test]
fn saving_the_new_studio_sheet_sends_add() {
    let (mut harness, worker) = harness_with("de", Vec::new());
    click(&mut harness, "Studios");
    click(&mut harness, "Studio hinzufügen");
    type_text(&mut harness, "  Studio C  ");

    click(&mut harness, "Speichern");

    assert_eq!(worker.commands(), [StoreCommand::Add(name("Studio C"))]);
    assert!(!has(&harness, "Neues Studio"), "sheet still open");
}

#[test]
fn an_open_sheet_blocks_the_sidebar() {
    let (mut harness, _worker) = on_studio_a();
    click(&mut harness, "Studio hinzufügen");

    click(&mut harness, "B");

    assert_eq!(harness.state().navigation.page(), Page::Studio(StudioId(1)));
    harness.get_by_label("Neues Studio");
}

// Edit and delete on the detail page.

#[test]
fn edit_opens_the_sheet_with_the_name_and_saving_a_change_renames() {
    let (mut harness, worker) = on_studio_a();

    click(&mut harness, "Bearbeiten");

    harness.get_by_label("Studio bearbeiten");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("A"));
    type_text(&mut harness, "x");
    click(&mut harness, "Speichern");
    assert_eq!(worker.commands(), [StoreCommand::Rename(StudioId(1), name("Ax"))]);
}

#[test]
fn saving_the_edit_sheet_unchanged_sends_nothing() {
    let (mut harness, worker) = on_studio_a();
    click(&mut harness, "Bearbeiten");

    click(&mut harness, "Speichern");

    assert_eq!(worker.commands(), Vec::new());
    assert!(!has(&harness, "Studio bearbeiten"), "sheet still open");
}

#[test]
fn delete_asks_first_and_cancelling_sends_nothing() {
    let (mut harness, worker) = on_studio_a();

    click(&mut harness, "Löschen");

    harness.get_by_label("Studio löschen?");
    harness.get_by_label_contains("„A“ wird endgültig gelöscht");
    press(&mut harness, egui::Key::Enter);
    assert!(has(&harness, "Studio löschen?"), "Enter closed it");
    press(&mut harness, egui::Key::Escape);
    assert!(!has(&harness, "Studio löschen?"), "Escape left it open");
    assert_eq!(worker.commands(), Vec::new());
}

#[test]
fn confirming_the_delete_sends_it_and_the_new_list_shows_the_studios_page() {
    let (mut harness, worker) = on_studio_a();
    click(&mut harness, "Löschen");

    // The detail page's button and the dialog's: the dialog's is the one on top.
    let buttons: Vec<_> = harness.query_all_by_role_and_label(Role::Button, "Löschen").collect();
    buttons.last().unwrap().click();
    harness.run();

    assert_eq!(worker.commands(), [StoreCommand::Delete(StudioId(1))]);
    assert!(!has(&harness, "Studio löschen?"), "dialog still open");
    worker.emit(StoreEvent::Studios(vec![studio(2, "B")]));
    harness.run();
    assert_eq!(heading(&harness), "Studios");
}

#[rstest::rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_delete_action_is_in_the_destructive_colour(#[case] theme: egui::Theme) {
    let (mut harness, _worker) = on_studio_a();
    harness.ctx.set_theme(theme);
    harness.run();

    let expected = crate::style::destructive(&harness.ctx.style_of(theme).visuals);
    let painted = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| has_label_color(&clipped.shape, "Löschen", expected));
    assert!(painted, "no Löschen text in {expected:?}");
}

fn has_label_color(shape: &egui::Shape, label: &str, color: egui::Color32) -> bool {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_label_color(shape, label, color)),
        egui::Shape::Text(text) => {
            text.galley.text().contains(label) && text.galley.job.sections.iter().any(|s| s.format.color == color)
        }
        _ => false,
    }
}

#[test]
fn the_detail_actions_are_touch_sized_and_labelled_in_english() {
    let (mut harness, _worker) = harness_with("en", vec![studio(1, "A")]);
    click(&mut harness, "Studios");
    click(&mut harness, "A");

    for label in ["Edit", "Delete"] {
        let rect = harness.get_by_role_and_label(Role::Button, label).rect();
        assert!(rect.height() >= MIN_TOUCH, "{label}: {rect:?}");
    }
}

// The error banner.

fn failed(kind: FailureKind, detail: &str) -> StoreEvent {
    StoreEvent::Failed(Failure::new(kind, detail))
}

#[rstest::rstest]
#[case::german(
    "de",
    "Die Studios konnten nicht geladen werden.",
    "Die Änderung konnte nicht gespeichert werden."
)]
#[case::english("en", "The studios could not be loaded.", "The change could not be saved.")]
fn a_load_failure_without_any_command_shows_the_load_wording(
    #[case] locale: &str,
    #[case] load_text: &str,
    #[case] save_text: &str,
) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));

    worker.emit(failed(FailureKind::Load, "no such table: studios"));
    harness.run();

    harness.get_by_label(load_text);
    harness.get_by_label("no such table: studios");
    assert!(!has(&harness, save_text), "save wording shown for a load failure");
    assert_eq!(worker.commands(), Vec::new());
}

#[test]
fn there_is_no_banner_without_a_failure() {
    let (harness, _worker) = on_studio_a();

    assert!(!has(&harness, "Die Änderung konnte nicht gespeichert werden."));
}

#[test]
fn a_failure_shows_the_banner_above_the_page_header_and_a_newer_one_replaces_it() {
    let (mut harness, worker) = on_studio_a();

    worker.emit(failed(FailureKind::Save, "disk full"));
    harness.run();

    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
    harness.get_by_label("disk full");
    let banner = harness.get_by_label("disk full").rect();
    let title = harness.get_by_role(Role::Heading).rect();
    assert!(banner.bottom() <= title.top(), "{banner:?} not above {title:?}");

    worker.emit(failed(FailureKind::Save, "locked"));
    harness.run();
    harness.get_by_label("locked");
    assert!(!has(&harness, "disk full"), "old text kept");
}

#[test]
fn dismissing_the_banner_removes_it_and_clears_the_error() {
    let (mut harness, worker) = on_studio_a();
    worker.emit(failed(FailureKind::Save, "disk full"));
    harness.run();

    click(&mut harness, "Meldung schließen");

    assert!(!has(&harness, "disk full"));
    assert_eq!(harness.state().last_error, None);
}

#[test]
fn the_startup_error_screen_has_no_banner() {
    rust_i18n::set_locale("de");
    let mut app = OH3App::new(
        Startup::Failed(StorageError::NoDataDir),
        Settings::default(),
        Language::German,
        || {},
    );
    app.last_error = Some(Failure::new(FailureKind::Save, "disk full"));
    let mut harness = test_harness(app);
    harness.run();

    assert!(!has(&harness, "Die Änderung konnte nicht gespeichert werden."));
}

// The Enter that activates a focused button is still in the frame in which the sheet it opens is first drawn.
#[rstest::rstest]
#[case::edit_on_the_detail_page("Bearbeiten", "Studio bearbeiten")]
#[case::add_row_in_the_sidebar("Studio hinzufügen", "Neues Studio")]
fn enter_on_the_button_that_opens_the_sheet_opens_it_and_keeps_it_open(#[case] button: &str, #[case] title: &str) {
    let (mut harness, worker) = on_studio_a();
    harness.get_by_role_and_label(Role::Button, button).focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert!(has(&harness, title), "{title} not open");
    assert_eq!(worker.commands(), Vec::new());
}
