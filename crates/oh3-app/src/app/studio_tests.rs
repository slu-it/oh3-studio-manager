//! View tests of adding, renaming and deleting studios and of the error banner, on the whole app.

use super::*;
use crate::style::SUB_ROW_HEIGHT;
use crate::test_support::{click, harness_with, sidebar_button, test_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{Page, StudioColor};
use oh3_storage::StorageError;
use oh3_ui::store::{FailureKind, FakeWorker, StoreEvent};
use oh3_ui::style::{MIN_TOUCH, SIDEBAR_WIDTH};
use oh3_ui::test_support::{filled_circles, has, heading, id, name, press, studio, type_text};

/// The German app with studios A (1) and B (2); the Studios submenu is open and studio A's page shown.
fn on_studio_a() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = harness_with("de", vec![studio(1, "A"), studio(2, "B")]);
    click(&mut harness, "Studios");
    click(&mut harness, "A");
    (harness, worker)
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

/// The painted texts in the sidebar that equal `text`, with the rects they were painted in.
fn sidebar_texts(harness: &Harness<'static, OH3App>, text: &str) -> Vec<egui::Rect> {
    oh3_ui::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(painted) if painted.galley.text() == text && painted.pos.x < SIDEBAR_WIDTH => {
                Some(painted.galley.rect.translate(painted.pos.to_vec2()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_add_rows_text_is_indented_like_a_studio_and_its_plus_centred_on_the_dot() {
    let (mut harness, _worker) = harness_with("de", vec![studio(1, "A")]);
    click(&mut harness, "Studios");

    let row = sidebar_button(&harness, "Studio hinzufügen").rect();
    let text = sidebar_texts(&harness, "Studio hinzufügen");
    let name = sidebar_texts(&harness, "A");
    let plus = sidebar_texts(&harness, egui_phosphor::regular::PLUS);
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let dots: Vec<_> = filled_circles(&harness, oh3_ui::studio_colors::fill(StudioColor::Blue, dark))
        .into_iter()
        .filter(|(centre, _)| centre.x < SIDEBAR_WIDTH)
        .collect();

    assert_eq!(
        (text.len(), name.len(), plus.len(), dots.len()),
        (1, 1, 1, 1),
        "{text:?} {plus:?} {dots:?}"
    );
    assert_eq!(text[0].left(), name[0].left(), "indent");
    assert!(
        (plus[0].center().x - dots[0].0.x).abs() < 0.01,
        "plus {:?}, dot {:?}",
        plus[0],
        dots[0]
    );
    assert!((text[0].center().y - row.center().y).abs() < 1.0, "{text:?} in {row:?}");
    assert!((plus[0].center().y - row.center().y).abs() < 1.0, "{plus:?} in {row:?}");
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
    assert_eq!(harness.state().navigation.page(), Page::Studio(id(1)));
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

    assert_eq!(
        worker.commands(),
        [StoreCommand::Add(name("Studio C"), StudioColor::Blue)]
    );
    assert!(!has(&harness, "Neues Studio"), "sheet still open");
}

#[test]
fn an_open_sheet_blocks_the_sidebar() {
    let (mut harness, _worker) = on_studio_a();
    click(&mut harness, "Studio hinzufügen");

    click(&mut harness, "B");

    assert_eq!(harness.state().navigation.page(), Page::Studio(id(1)));
    harness.get_by_label("Neues Studio");
}

// Edit and delete on the detail page.

#[test]
fn edit_opens_the_sheet_with_the_name_and_saving_a_change_updates() {
    let (mut harness, worker) = on_studio_a();

    click(&mut harness, "Bearbeiten");

    harness.get_by_label("Studio bearbeiten");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("A"));
    type_text(&mut harness, "x");
    click(&mut harness, "Speichern");
    assert_eq!(
        worker.commands(),
        [StoreCommand::Update(id(1), name("Ax"), StudioColor::Blue)]
    );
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
fn delete_asks_first_and_cancelling_sends_only_the_count_request() {
    let (mut harness, worker) = on_studio_a();

    click(&mut harness, "Löschen");

    harness.get_by_label("Studio löschen?");
    harness.get_by_label_contains("„A“ wird endgültig gelöscht");
    press(&mut harness, egui::Key::Enter);
    assert!(has(&harness, "Studio löschen?"), "Enter closed it");
    press(&mut harness, egui::Key::Escape);
    assert!(!has(&harness, "Studio löschen?"), "Escape left it open");
    assert_eq!(worker.commands(), [StoreCommand::CountEntries(CountOf::Studio(id(1)))]);
}

#[test]
fn confirming_the_delete_sends_it_and_the_new_list_shows_the_studios_page() {
    let (mut harness, worker) = on_studio_a();
    click(&mut harness, "Löschen");

    // The detail page's button and the dialog's: the dialog's is the one on top.
    let buttons: Vec<_> = harness.query_all_by_role_and_label(Role::Button, "Löschen").collect();
    buttons.last().unwrap().click();
    harness.run();

    assert_eq!(
        worker.commands(),
        [
            StoreCommand::CountEntries(CountOf::Studio(id(1))),
            StoreCommand::Delete(id(1))
        ]
    );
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

    let expected = oh3_ui::style::destructive(&harness.ctx.style_of(theme).visuals);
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
    "Die Daten konnten nicht geladen werden.",
    "Die Änderung konnte nicht gespeichert werden."
)]
#[case::english("en", "The data could not be loaded.", "The change could not be saved.")]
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
    // Only the Overview's calendar asked for something: its week's entries.
    let (watches, others): (Vec<_>, Vec<_>) = worker
        .commands()
        .into_iter()
        .partition(|command| matches!(command, StoreCommand::Watch(_)));
    assert!(others.is_empty(), "{others:?}");
    assert!(!watches.is_empty(), "the calendar watched nothing");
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
        BackupSettings::default(),
        None,
        Language::German,
        || {},
    );
    app.last_error = Some(Failure::new(FailureKind::Save, "disk full"));
    let mut harness = test_harness(app);
    harness.run();

    assert!(!has(&harness, "Die Änderung konnte nicht gespeichert werden."));
}

// The focused button blocks Enter here; the opening frame is covered by `the_frame_the_sheet_opens_in_ignores_enter`.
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
