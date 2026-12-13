//! View tests of the sheet and the dialog, on a bare [`Dialogs`] with a recording `send`.

use super::*;
use crate::style;
use crate::test_support::{click_button, id, name, press, shapes, studio, type_text};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::StudioColor;

struct Fixture {
    dialogs: Dialogs,
    sent: Vec<StoreCommand>,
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

    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Add(name("Studio C"), StudioColor::Blue)]
    );
    assert!(!is_open(&harness, "Neues Studio"), "still open");
}

#[test]
fn enter_in_the_field_saves() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Add(name("Studio C"), StudioColor::Blue)]
    );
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

    click_button(&mut harness, "Abbrechen");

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
    assert_eq!(
        harness.state().sent,
        [StoreCommand::Add(name("Studio C"), StudioColor::Blue)]
    );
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
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Update(id(7), name("Studio A 2"), StudioColor::Blue)]
    );
    assert!(!is_open(&harness, "Studio bearbeiten"), "still open");
}

/// Studio A (7) in `color`.
fn studio_in(color: StudioColor) -> oh3_core::Studio {
    oh3_core::Studio {
        color,
        ..studio(7, "Studio A")
    }
}

#[rstest::rstest]
#[case::blue(StudioColor::Blue)]
#[case::red(StudioColor::Red)]
fn saving_an_unchanged_name_closes_without_a_command(#[case] color: StudioColor) {
    let mut harness = harness("de", |d| d.open_edit(&studio_in(color)));

    click_button(&mut harness, "Speichern");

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

    click_button(&mut harness, "Löschen");

    assert_eq!(harness.state().sent, [StoreCommand::Delete(id(7))]);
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

    click_button(&mut harness, "Abbrechen");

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

#[rstest::rstest]
fn the_dialog_buttons_are_touch_sized_and_right_aligned_delete_last(
    #[values(("de", "Abbrechen", "Löschen", DELETE_TITLE, "„Studio A“ wird endgültig gelöscht. Das kann nicht rückgängig gemacht werden."), ("en", "Cancel", "Delete", "Delete studio?", "\"Studio A\" will be deleted permanently. This cannot be undone."))]
    texts: (&str, &str, &str, &str, &str),
    #[values(egui::vec2(800.0, 500.0), egui::vec2(1200.0, 800.0))] size: egui::Vec2,
) {
    let (locale, cancel, delete, title, text) = texts;
    let harness = harness_sized(locale, size, |d| d.ask_delete(&studio(7, "Studio A")));

    let title = harness.get_by_label(title).rect();
    let text = harness.get_by_label(text).rect();
    let cancel = harness.get_by_role_and_label(Role::Button, cancel).rect();
    let delete = harness.get_by_role_and_label(Role::Button, delete).rect();
    let centre = size.x / 2.0;
    assert_button_row(cancel, delete, text, centre - 180.0, centre + 180.0);
    assert_disjoint(&[("title", title), ("text", text), ("Cancel", cancel), ("Delete", delete)]);
    assert!(
        cancel.width() >= 128.0 && delete.width() >= 128.0,
        "{cancel:?} {delete:?}"
    );
    assert!(cancel.height() >= style::MIN_TOUCH && delete.height() >= style::MIN_TOUCH);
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
    let narrow = harness_sized("de", egui::vec2(400.0, 600.0), Dialogs::open_new);

    let field = |h: &Harness<'static, Fixture>| h.get_by_role(Role::TextInput).rect();
    let save = |h: &Harness<'static, Fixture>| h.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!((field(&wide).width() - 440.0).abs() < 1.0, "{:?}", field(&wide));
    assert!((save(&wide).right() - 620.0).abs() < 1.0, "{:?}", save(&wide));
    // 400 less 16 on each side, less the padding (the two buttons need 264, so 300 would be too narrow for them).
    assert!((field(&narrow).width() - 328.0).abs() < 1.0, "{:?}", field(&narrow));
    assert!((save(&narrow).right() - 364.0).abs() < 1.0, "{:?}", save(&narrow));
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
        [StoreCommand::Update(id(7), name("Studio A 2"), StudioColor::Blue)]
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

/// Asserts that no two of the named rects overlap.
fn assert_disjoint(rects: &[(&str, egui::Rect)]) {
    for (i, (a_name, a)) in rects.iter().enumerate() {
        for (b_name, b) in &rects[i + 1..] {
            assert!(!a.intersects(*b), "{a_name} {a:?} overlaps {b_name} {b:?}");
        }
    }
}

/// Asserts that the buttons sit right-aligned in one row under `above`, inside `[left, right]`, Cancel left of the action.
fn assert_button_row(cancel: egui::Rect, action: egui::Rect, above: egui::Rect, left: f32, right: f32) {
    assert!(
        above.bottom() <= cancel.top() && above.bottom() <= action.top(),
        "row not below {above:?}"
    );
    assert!(cancel.right() < action.left(), "Cancel {cancel:?}, action {action:?}");
    assert!((action.right() - right).abs() < 1.0, "action {action:?} not at {right}");
    assert!(cancel.left() >= left, "Cancel {cancel:?} left of {left}");
    assert!((cancel.center().y - action.center().y).abs() < 1.0, "not in one row");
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
fn a_button_with_a_long_label_grows_instead_of_sticking_out() {
    rust_i18n::set_locale("en");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 300.0))
        .with_context_setup(style::apply)
        .build_ui(|ui| {
            ui.set_width(500.0);
            let cancel = buttons::Choice::new("Cancel", buttons::Look::Plain);
            let action = buttons::Choice::new("An action label of forty characters!!", buttons::Look::Emphasised);
            buttons::button_row(ui, &cancel, &action);
        });
    harness.run();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    let action = harness
        .get_by_role_and_label(Role::Button, "An action label of forty characters!!")
        .rect();
    assert!(action.width() > 128.0, "{action:?}");
    assert!(action.right() <= 500.0 + 8.0 + 1.0, "action {action:?} sticks out");
    assert!(cancel.left() >= 8.0 - 1.0, "Cancel {cancel:?} sticks out left");
    assert!(cancel.right() < action.left(), "{cancel:?} {action:?}");
}

#[test]
fn buttons_wider_than_the_row_overflow_to_the_right_not_the_left() {
    rust_i18n::set_locale("en");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 300.0))
        .with_context_setup(style::apply)
        .build_ui(|ui| {
            ui.set_width(400.0);
            let cancel = buttons::Choice::new("Cancel", buttons::Look::Plain);
            let action = buttons::Choice::new("An action label of forty characters!!", buttons::Look::Plain);
            buttons::button_row(ui, &cancel, &action);
        });
    harness.run();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    // The row starts at the panel's margin (8 pt), as in the test above.
    assert!((cancel.left() - 8.0).abs() < 1.0, "Cancel {cancel:?} left of the row");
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
fn tab_from_the_field_reaches_cancel_then_save() {
    let mut harness = harness("de", |d| d.open_edit(&studio(7, "Studio A")));
    assert!(harness.get_by_role(Role::TextInput).is_focused(), "setup");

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
