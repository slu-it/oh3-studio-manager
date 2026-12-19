//! The errors the sheet shows: when, where and in which words.

use rstest::rstest;

use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_core::{FieldError, StudioError, TimeError};
use oh3_ui::test_support::save_is_disabled;

#[test]
fn the_title_shows_its_error_once_edited_and_save_is_disabled() {
    let error = "Höchstens 100 Zeichen";
    let mut harness = new_sheet("de", new_draft());
    assert!(!has_text(&harness, error), "error before any edit");

    type_into(&mut harness, "Titel", &"x".repeat(101));

    harness.get_by_role_and_label(Role::Label, error);
    assert!(save_is_disabled(&harness));
}

#[test]
fn a_note_over_2000_characters_shows_its_error() {
    let mut harness = new_sheet("de", new_draft());
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    note.type_text(&"x".repeat(2001));
    // The note scrolls to the cursor over a few frames.
    harness.run_steps(12);

    harness.get_by_role_and_label(Role::Label, "Höchstens 2000 Zeichen");
    assert!(save_is_disabled(&harness));
}

/// Each error through the function that words it, in `locale`: swapped or missing texts fail.
#[rstest]
#[case::studio(|| fields::studio_error(StudioError::NoStudio), "Please choose a studio")]
#[case::too_long(|| crate::dialogs::fields::field_error(FieldError::TooLong { max: 100 }), "At most 100 characters")]
#[case::phone(|| crate::dialogs::fields::field_error(FieldError::InvalidPhone), "Only digits, spaces and + - / ( )")]
#[case::email(
    || crate::dialogs::fields::field_error(FieldError::InvalidEmail),
    "Please enter an email address like name@example.com"
)]
#[case::people(|| crate::dialogs::fields::field_error(FieldError::InvalidPeople), "A whole number from 1 to 999")]
#[case::end(|| fields::time_error(TimeError::EndNotAfterStart), "The end must be after the start")]
#[case::start(
    || fields::time_error(TimeError::StartAtMidnightEnd),
    "A start of 24:00 is not possible"
)]
fn the_error_texts_exist_in_english(#[case] text_of: fn() -> String, #[case] expected: &str) {
    rust_i18n::set_locale("en");

    assert_eq!(text_of(), expected);
}

#[test]
fn an_error_goes_when_the_field_is_fixed_and_save_is_enabled_again() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", &"x".repeat(101));
    assert!(save_is_disabled(&harness), "setup");

    text_field(&harness, "Titel").focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    type_into(&mut harness, "Titel", "Shooting");

    assert!(!has_text(&harness, "Höchstens 100 Zeichen"));
    assert!(!save_is_disabled(&harness));
}

#[test]
fn an_end_not_after_the_start_shows_its_error_and_disables_save() {
    let mut harness = new_sheet("de", draft_with(Some(1), quarter(12, 0), quarter(12, 15)));
    assert!(
        !has_text(&harness, "Das Ende muss nach dem Beginn liegen"),
        "before the edit"
    );

    pick(&mut harness, "Ende", "12:00");

    harness.get_by_role_and_label(Role::Label, "Das Ende muss nach dem Beginn liegen");
    assert!(save_is_disabled(&harness));
}

#[test]
fn a_missing_studio_shows_its_error_after_a_save_attempt_with_enter_and_not_before() {
    let error = "Bitte ein Studio wählen";
    let mut harness = new_sheet("de", draft_with(None, quarter(12, 0), quarter(13, 0)));
    assert!(!has_text(&harness, error), "shown before any edit or attempt");
    assert!(save_is_disabled(&harness), "Save enabled");

    harness.key_press(egui::Key::Enter);
    harness.run();

    harness.get_by_role_and_label(Role::Label, error);
    assert!(save_is_disabled(&harness));
}

#[rstest]
#[case::start_at_midnight(
    draft_with(Some(1), Quarter::END_OF_DAY, Quarter::END_OF_DAY),
    "Beginn 24:00 ist nicht möglich"
)]
#[case::end_not_after_start(
    draft_with(Some(1), quarter(12, 0), quarter(12, 0)),
    "Das Ende muss nach dem Beginn liegen"
)]
fn a_draft_that_opens_with_an_invalid_time_shows_the_time_error_at_once(
    #[case] draft: EntryDraft,
    #[case] error: &str,
) {
    let harness = new_sheet("de", draft);

    harness.get_by_role_and_label(Role::Label, error);
    assert!(save_is_disabled(&harness));
}
