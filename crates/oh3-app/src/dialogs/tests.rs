//! View tests of the sheet and the dialog, on a bare [`Dialogs`] with a recording `send`.

use super::*;
use crate::style;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{StudioId, StudioName};

struct Fixture {
    dialogs: Dialogs,
    sent: Vec<StoreCommand>,
}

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
fn harness(locale: &str, open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    harness_sized(locale, egui::vec2(800.0, 600.0), open)
}

fn harness_sized(locale: &str, size: egui::Vec2, open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let mut dialogs = Dialogs::default();
    open(&mut dialogs);
    let fixture = Fixture {
        dialogs,
        sent: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let Fixture { dialogs, sent } = fixture;
                dialogs.show(ui.ctx(), |command| sent.push(command));
            },
            fixture,
        );
    harness.run();
    harness
}

fn new_sheet() -> Harness<'static, Fixture> {
    harness("de", Dialogs::open_new)
}

fn is_open(harness: &Harness<'static, Fixture>, title: &str) -> bool {
    harness.query_by_label(title).is_some()
}

fn press(harness: &mut Harness<'static, Fixture>, key: egui::Key) {
    harness.key_press(key);
    harness.run();
}

fn click(harness: &mut Harness<'static, Fixture>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

fn type_text(harness: &mut Harness<'static, Fixture>, text: &str) {
    harness.get_by_role(Role::TextInput).type_text(text);
    harness.run();
}

fn field_text(harness: &Harness<'static, Fixture>) -> String {
    harness.get_by_role(Role::TextInput).value().unwrap_or_default()
}

fn save_is_disabled(harness: &Harness<'static, Fixture>) -> bool {
    harness
        .get_by_role_and_label(Role::Button, "Speichern")
        .accesskit_node()
        .is_disabled()
}

#[test]
fn a_new_sheet_has_a_focused_empty_field_a_disabled_save_and_a_hint() {
    let harness = new_sheet();

    assert!(is_open(&harness, "Neues Studio"), "title");
    harness.get_by_label("Name");
    assert!(harness.get_by_role(Role::TextInput).is_focused(), "focused");
    assert_eq!(field_text(&harness), "");
    assert!(save_is_disabled(&harness), "Save enabled");
    harness.get_by_label("Bitte einen Namen eingeben");
}

#[test]
fn a_valid_name_enables_save_and_hides_the_hint() {
    let mut harness = new_sheet();

    type_text(&mut harness, "A");

    assert!(!save_is_disabled(&harness), "Save disabled");
    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none(), "hint");
}

#[test]
fn saving_sends_the_trimmed_name_and_closes_the_sheet() {
    let mut harness = new_sheet();
    type_text(&mut harness, "  Studio C  ");

    click(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, [StoreCommand::Add(name("Studio C"))]);
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn enter_in_the_field_saves() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, [StoreCommand::Add(name("Studio C"))]);
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn enter_with_no_valid_name_does_nothing() {
    let mut harness = new_sheet();
    type_text(&mut harness, "   ");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, "Neues Studio"), "closed");
}

#[test]
fn escape_cancels_without_a_command() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");
    assert!(is_open(&harness, "Neues Studio"), "setup");

    press(&mut harness, egui::Key::Escape);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn the_cancel_button_cancels_without_a_command() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");

    click(&mut harness, "Abbrechen");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn a_click_outside_the_sheet_keeps_it_open_with_its_text() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");
    let corner = egui::pos2(5.0, 5.0);

    harness.hover_at(corner);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: corner,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert!(is_open(&harness, "Neues Studio"), "closed");
    assert_eq!(field_text(&harness), "Studio C");
    // The click took the field's focus; with nothing focused Enter still saves.
    press(&mut harness, egui::Key::Enter);
    assert_eq!(harness.state().sent, [StoreCommand::Add(name("Studio C"))]);
}

#[test]
fn enter_on_the_focused_cancel_button_cancels_instead_of_saving() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");
    harness.get_by_role_and_label(Role::Button, "Abbrechen").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn the_field_takes_at_most_the_longest_name() {
    let mut harness = new_sheet();

    type_text(&mut harness, &"x".repeat(oh3_core::MAX_NAME_CHARS + 20));

    assert_eq!(field_text(&harness).chars().count(), oh3_core::MAX_NAME_CHARS);
}

#[test]
fn editing_starts_with_the_current_name_and_renames_when_changed() {
    let mut harness = harness("de", |d| d.open_edit(&studio(7, "Studio A")));
    assert!(is_open(&harness, "Studio bearbeiten"), "title");
    assert_eq!(field_text(&harness), "Studio A");

    type_text(&mut harness, " 2");
    click(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Rename(StudioId(7), name("Studio A 2"))]
    );
    assert!(!is_open(&harness, "Studio bearbeiten"), "still open");
}

#[test]
fn saving_an_unchanged_name_closes_without_a_command() {
    let mut harness = harness("de", |d| d.open_edit(&studio(7, "Studio A")));

    click(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, "Studio bearbeiten"), "still open");
}

#[test]
fn the_sheet_speaks_english() {
    let harness = harness("en", Dialogs::open_new);

    harness.get_by_label("New studio");
    harness.get_by_role_and_label(Role::Button, "Save");
    harness.get_by_role_and_label(Role::Button, "Cancel");
    harness.get_by_label("Please enter a name");
}

#[test]
fn the_buttons_and_the_field_are_touch_sized() {
    let harness = new_sheet();

    for label in ["Speichern", "Abbrechen"] {
        let rect = harness.get_by_role_and_label(Role::Button, label).rect();
        assert!(rect.height() >= style::MIN_TOUCH, "{label}: {rect:?}");
    }
    let field = harness.get_by_role(Role::TextInput).rect();
    assert!(field.height() >= style::MIN_TOUCH, "field: {field:?}");
}

fn asking() -> Harness<'static, Fixture> {
    harness("de", |d| d.ask_delete(&studio(7, "Studio A")))
}

const DELETE_TITLE: &str = "Studio löschen?";

/// Every shape painted in the last frame, nested shape lists flattened.
fn shapes(harness: &Harness<'static, Fixture>) -> Vec<egui::Shape> {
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

/// The colour `text` was painted in.
fn text_color(harness: &Harness<'static, Fixture>, text: &str) -> egui::Color32 {
    let found = shapes(harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.job.sections[0].format.color),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{text} not painted"))
}

#[test]
fn the_dialog_names_the_studio_and_warns_it_cannot_be_undone() {
    let harness = asking();

    assert!(is_open(&harness, DELETE_TITLE), "title");
    harness.get_by_label("„Studio A“ wird endgültig gelöscht. Das kann nicht rückgängig gemacht werden.");
}

#[test]
fn deleting_sends_the_delete_command_and_closes_the_dialog() {
    let mut harness = asking();

    click(&mut harness, "Löschen");

    assert_eq!(harness.state().sent, [StoreCommand::Delete(StudioId(7))]);
    assert!(!is_open(&harness, DELETE_TITLE), "still open");
}

#[test]
fn escape_closes_the_dialog_without_a_command() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Escape);

    assert!(!is_open(&harness, DELETE_TITLE), "still open");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn the_cancel_button_closes_the_dialog_without_a_command() {
    let mut harness = asking();

    click(&mut harness, "Abbrechen");

    assert!(!is_open(&harness, DELETE_TITLE), "still open");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn enter_does_nothing_because_no_button_has_focus() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, DELETE_TITLE), "closed");
}

#[test]
fn a_click_outside_the_dialog_keeps_it_open() {
    let mut harness = asking();
    let corner = egui::pos2(5.0, 5.0);

    harness.hover_at(corner);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: corner,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert!(is_open(&harness, DELETE_TITLE), "closed");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn cancel_is_emphasised() {
    let harness = asking();
    let visuals = egui::Visuals::dark();

    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let emphasised = shapes(&harness).into_iter().any(|shape| {
        matches!(shape, egui::Shape::Rect(rect) if rect.fill == visuals.selection.bg_fill && rect.rect.contains_rect(cancel.shrink(2.0)))
    });
    assert!(emphasised, "no emphasised fill behind Cancel");
}

#[rstest::rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn delete_is_in_the_destructive_colour(#[case] theme: egui::Theme) {
    let mut harness = asking();
    harness.ctx.set_theme(theme);
    harness.run();

    assert_eq!(
        text_color(&harness, "Löschen"),
        style::destructive(&harness.ctx.style_of(theme).visuals)
    );
}

#[test]
fn the_dialog_buttons_are_touch_sized_and_right_aligned_delete_last() {
    let harness = asking();

    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    assert!(cancel.height() >= style::MIN_TOUCH && delete.height() >= style::MIN_TOUCH);
    assert!(cancel.right() < delete.left(), "Cancel {cancel:?}, Delete {delete:?}");
    let title = harness.get_by_label(DELETE_TITLE).rect();
    assert!(
        delete.right() > title.center().x,
        "buttons not right of the title's middle"
    );
}

#[test]
fn the_dialog_speaks_english() {
    let harness = harness("en", |d| d.ask_delete(&studio(7, "Studio A")));

    harness.get_by_label("Delete studio?");
    harness.get_by_label("\"Studio A\" will be deleted permanently. This cannot be undone.");
    harness.get_by_role_and_label(Role::Button, "Delete");
    harness.get_by_role_and_label(Role::Button, "Cancel");
}

/// Where the sheet's and the dialog's content ends on the right: the window's middle plus half the modal's width, less
/// its padding (20 pt).
#[test]
fn the_sheet_is_480_wide_or_narrower_in_a_narrow_window() {
    let wide = harness_sized("de", egui::vec2(800.0, 600.0), Dialogs::open_new);
    let narrow = harness_sized("de", egui::vec2(300.0, 600.0), Dialogs::open_new);

    let field = |h: &Harness<'static, Fixture>| h.get_by_role(Role::TextInput).rect();
    let save = |h: &Harness<'static, Fixture>| h.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!((field(&wide).width() - 440.0).abs() < 1.0, "{:?}", field(&wide));
    assert!((save(&wide).right() - 620.0).abs() < 1.0, "{:?}", save(&wide));
    // 300 less 16 on each side, less the padding.
    assert!((field(&narrow).width() - 228.0).abs() < 1.0, "{:?}", field(&narrow));
    assert!((save(&narrow).right() - 264.0).abs() < 1.0, "{:?}", save(&narrow));
}

#[test]
fn the_dialog_is_400_wide() {
    let harness = asking();

    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    assert!((delete.right() - 580.0).abs() < 1.0, "{delete:?}");
}

#[test]
fn text_and_enter_in_one_frame_save_what_was_typed() {
    let mut harness = harness("de", |d| d.open_edit(&studio(7, "Studio A")));

    // `Harness::step` runs one frame per queued event, so the events go straight into the frame's input.
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::Text(" 2".to_owned()));
    for pressed in [true, false] {
        events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.step();
    harness.run();

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Rename(StudioId(7), name("Studio A 2"))]
    );
}

#[test]
fn tab_then_enter_cancels_because_cancel_is_first_in_focus_order() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Tab);
    assert!(
        harness.get_by_role_and_label(Role::Button, "Abbrechen").is_focused(),
        "Cancel not focused"
    );
    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, DELETE_TITLE), "Enter on Cancel should close it");
}

#[test]
fn the_header_has_cancel_left_the_title_centred_and_save_right() {
    let harness = new_sheet();

    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let title = harness.get_by_label("Neues Studio").rect();
    let field = harness.get_by_role(Role::TextInput).rect();
    assert!(
        (cancel.left() - field.left()).abs() < 1.0,
        "Cancel {cancel:?}, field {field:?}"
    );
    assert!(
        (save.right() - field.right()).abs() < 1.0,
        "Save {save:?}, field {field:?}"
    );
    assert!((title.center().x - 400.0).abs() < 1.0, "title {title:?}");
    assert!(cancel.right() < title.left(), "Cancel {cancel:?}, title {title:?}");
    assert!(title.right() < save.left(), "title {title:?}, Save {save:?}");
}

#[test]
fn undo_in_one_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let mut harness = harness("de", |d| d.open_edit(&studio(1, "Studio A")));
    type_text(&mut harness, " typed");
    click(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit(&studio(2, "Studio B"));
    harness.run();
    assert_eq!(field_text(&harness), "Studio B", "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(field_text(&harness), "Studio B");
}
