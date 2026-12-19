//! View tests of the studio sheet: what Save and Enter do with the name (the harness is in `tests.rs`).

use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_core::StudioColor;
use oh3_ui::test_support::{click_button, id, name, press, save_is_disabled, studio, type_text};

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

/// An event of the Enter key going down. egui itself marks a press of a key that is already down as a repeat.
fn enter_down() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_held_enter_does_not_save_the_studio_sheet() {
    let mut harness = new_sheet();
    // The first press finds no name and saves nothing; the key stays down.
    harness.event(enter_down());
    harness.run();
    // Enter took the focus from the field.
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    type_text(&mut harness, "Studio C");

    harness.event(enter_down());
    harness.run();

    assert_eq!(harness.state().sent, []);
    assert!(is_open(&harness, "Neues Studio"), "closed");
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
fn editing_starts_with_the_current_name_and_updates_when_changed() {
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
    harness.get_by_label("Colour");
    assert_eq!(
        swatch_names(&harness),
        ["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink"]
    );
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
