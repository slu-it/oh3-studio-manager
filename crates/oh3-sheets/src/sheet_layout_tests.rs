//! View tests of how the studio sheet and the dialogs lay out and take the keyboard (the harness is in `tests.rs`).

use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_ui::style;
use oh3_ui::test_support::{click_button, press, studio, type_text};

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

/// Where the sheet's and the dialog's content ends on the right: the window's middle plus half the modal's width, less
/// its padding (20 pt).
#[test]
fn the_sheet_is_480_wide_or_narrower_in_a_narrow_window() {
    let wide = harness_sized("de", egui::vec2(800.0, 600.0), Dialogs::open_new);
    let narrow = harness_sized("de", egui::vec2(400.0, 600.0), Dialogs::open_new);

    let field = |h: &Harness<'static, Fixture>| h.get_by_role(Role::TextInput).rect();
    let save = |h: &Harness<'static, Fixture>| h.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!((field(&wide).width() - 440.0).abs() < 1.0, "{:?}", field(&wide));
    assert!((save(&wide).right() - 620.0).abs() < 1.0, "{:?}", save(&wide));
    // 400 less 16 on each side, less the padding (the two buttons need 264, so 300 would be too narrow for them).
    assert!((field(&narrow).width() - 328.0).abs() < 1.0, "{:?}", field(&narrow));
    assert!((save(&narrow).right() - 364.0).abs() < 1.0, "{:?}", save(&narrow));
}

#[rstest::rstest]
fn the_sheet_has_the_title_on_top_and_the_buttons_right_at_the_end(
    #[values(("de", "Neues Studio", "Studio bearbeiten", "Abbrechen", "Speichern", "Bitte einen Namen eingeben"), ("en", "New studio", "Edit studio", "Cancel", "Save", "Please enter a name"))]
    texts: (&str, &str, &str, &str, &str, &str),
    #[values(egui::vec2(800.0, 500.0), egui::vec2(1200.0, 800.0))] size: egui::Vec2,
    #[values(false, true)] edit: bool,
) {
    let (locale, new_title, edit_title, cancel, save, hint) = texts;
    let title = if edit { edit_title } else { new_title };
    let harness = harness_sized(locale, size, |dialogs| {
        if edit {
            dialogs.open_edit(&studio(7, "Studio A"));
        } else {
            dialogs.open_new();
        }
    });

    let title = harness.get_by_label(title).rect();
    let field = harness.get_by_role(Role::TextInput).rect();
    // The hint shows only for a blank name (a new sheet); the row is then below it, else below the field.
    let hint = harness.query_by_label(hint).map(|node| node.rect());
    assert_eq!(hint.is_some(), !edit, "hint");
    let cancel = harness.get_by_role_and_label(Role::Button, cancel).rect();
    let save = harness.get_by_role_and_label(Role::Button, save).rect();
    assert!(
        title.bottom() <= field.top(),
        "title {title:?} not above field {field:?}"
    );
    assert!(
        title.left() >= field.left() - 1.0 && title.right() <= field.right() + 1.0,
        "title {title:?}"
    );
    assert!(
        (title.left() - field.left()).abs() < 1.0,
        "title not left-aligned: {title:?}"
    );
    assert_button_row(cancel, save, hint.unwrap_or(field), field.left(), field.right());
    assert_disjoint(&[
        ("title", title),
        ("field", field),
        ("hint", hint.unwrap_or(egui::Rect::NOTHING)),
        ("Cancel", cancel),
        ("Save", save),
    ]);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    for rect in [title, field, cancel, save] {
        assert!(window.contains_rect(rect), "{rect:?} outside the window");
    }
}

#[test]
fn the_frame_the_sheet_opens_in_ignores_enter() {
    // The Enter that pressed the button opening the sheet is still in that frame; nothing has the focus yet.
    let mut harness = harness("de", |_| {});
    harness.key_press(egui::Key::Enter);
    harness.state_mut().dialogs.open_edit(&studio(7, "Studio A"));

    harness.run();

    assert!(
        is_open(&harness, "Studio bearbeiten"),
        "closed by the Enter that opened it"
    );
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn the_sheet_keeps_its_height_when_the_hint_goes_away() {
    let mut harness = new_sheet();
    let blank = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    harness.get_by_label("Bitte einen Namen eingeben");

    type_text(&mut harness, "A");

    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none(), "setup");
    let valid = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert_eq!(valid, blank, "the buttons moved when the hint went away");
}

#[test]
fn tab_from_the_field_reaches_the_swatches_then_cancel_then_save() {
    let mut harness = harness("de", |d| d.open_edit(&studio(7, "Studio A")));
    assert!(harness.get_by_role(Role::TextInput).is_focused(), "setup");

    for name in ["Rot", "Orange", "Gelb", "Grün", "Türkis", "Blau", "Lila", "Pink"] {
        press(&mut harness, egui::Key::Tab);
        assert_eq!(focused(&harness).as_deref(), Some(name));
    }
    press(&mut harness, egui::Key::Tab);
    assert!(
        harness.get_by_role_and_label(Role::Button, "Abbrechen").is_focused(),
        "Cancel"
    );
    press(&mut harness, egui::Key::Tab);
    assert!(
        harness.get_by_role_and_label(Role::Button, "Speichern").is_focused(),
        "Save"
    );
}

#[test]
fn undo_in_one_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let mut harness = harness("de", |d| d.open_edit(&studio(1, "Studio A")));
    type_text(&mut harness, " typed");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit(&studio(2, "Studio B"));
    harness.run();
    assert_eq!(field_text(&harness), "Studio B", "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(field_text(&harness), "Studio B");
}
