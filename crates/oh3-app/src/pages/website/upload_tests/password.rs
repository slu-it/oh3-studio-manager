//! The password's three states on the tab: unknown, loading, known (ADR 0027).

use rstest::rstest;

use super::*;

fn off() -> UploadSettings {
    let mut settings = on();
    settings.enabled = false;
    settings
}

#[test]
fn a_ticked_form_with_an_unknown_password_asks_for_the_load_once() {
    let mut harness = tab("de", on());

    change(&mut harness, |fixture| fixture.password = PasswordState::Unknown);
    assert!(matches!(asked(&mut harness).as_slice(), [UploadRequest::LoadPassword]));
    harness.run();
    harness.run();
    change(&mut harness, |_| {});

    assert!(asked(&mut harness).is_empty(), "not again in later frames");
}

#[test]
fn an_unticked_form_asks_for_the_load_only_once_the_box_is_ticked() {
    let mut harness = tab("de", off());
    change(&mut harness, |fixture| fixture.password = PasswordState::Unknown);
    assert!(
        asked(&mut harness).is_empty(),
        "no keychain prompt before a user action"
    );

    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();

    assert!(matches!(asked(&mut harness).as_slice(), [UploadRequest::LoadPassword]));
}

#[rstest]
#[case::loading(PasswordState::Loading)]
#[case::none_stored(PasswordState::Known(None))]
#[case::stored(PasswordState::Known(Some(Where::Keychain)))]
fn a_password_that_is_loading_or_known_is_not_asked_for(#[case] state: PasswordState) {
    let mut harness = tab("de", on());

    change(&mut harness, |fixture| fixture.password = state);

    assert!(asked(&mut harness).is_empty());
}

#[rstest]
#[case::unknown_de(
    "de",
    PasswordState::Unknown,
    "Passwort",
    "wird geladen …",
    "Speichern",
    "Verbindung testen"
)]
#[case::loading_de(
    "de",
    PasswordState::Loading,
    "Passwort",
    "wird geladen …",
    "Speichern",
    "Verbindung testen"
)]
#[case::unknown_en("en", PasswordState::Unknown, "Password", "loading …", "Save", "Test connection")]
#[case::loading_en("en", PasswordState::Loading, "Password", "loading …", "Save", "Test connection")]
fn while_the_password_loads_the_field_says_so_and_the_empty_field_blocks_nothing(
    #[case] locale: &str,
    #[case] state: PasswordState,
    #[case] field: &str,
    #[case] hint: &str,
    #[case] save: &str,
    #[case] test: &str,
) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.password = state);
    // The field was visited and left: a missing password would be named now.
    harness.get_by_role_and_label(Role::PasswordInput, field).focus();
    harness.run();
    press(&mut harness, egui::Key::Tab);

    assert_eq!(placeholder(&harness, field).as_deref(), Some(hint));
    assert!(!disabled(&harness, save));
    assert!(!disabled(&harness, test));
    assert!(!label_exists(&harness, "Bitte ein Passwort angeben."));
    assert!(!label_exists(&harness, "Please enter a password."));
}

#[test]
fn the_other_checks_still_block_while_the_password_loads() {
    let mut settings = on();
    settings.user.clear();
    let mut harness = tab("de", settings);

    change(&mut harness, |fixture| fixture.password = PasswordState::Loading);

    assert!(disabled(&harness, "Speichern"));
    assert!(disabled(&harness, "Verbindung testen"));
}

#[test]
fn an_answer_of_none_stored_names_the_missing_password_and_blocks_the_buttons() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| fixture.password = PasswordState::Loading);
    harness.get_by_role_and_label(Role::PasswordInput, "Passwort").focus();
    harness.run();
    press(&mut harness, egui::Key::Tab);

    change(&mut harness, |fixture| fixture.password = PasswordState::Known(None));

    harness.get_by_role_and_label(Role::Label, "Bitte ein Passwort angeben.");
    assert!(disabled(&harness, "Speichern"));
    assert!(disabled(&harness, "Verbindung testen"));
    assert_eq!(placeholder(&harness, "Passwort"), None);
}

#[test]
fn an_answer_of_a_stored_password_shows_the_saved_hint() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| fixture.password = PasswordState::Loading);

    change(&mut harness, |fixture| {
        fixture.password = PasswordState::Known(Some(Where::Keychain));
    });

    assert_eq!(placeholder(&harness, "Passwort").as_deref(), Some("gespeichert"));
    assert!(!disabled(&harness, "Speichern"));
}

#[test]
fn a_save_in_the_frame_the_load_is_due_is_not_lost_to_it() {
    let mut harness = tab("de", on());
    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();
    // No frame between the unknown state and the key: the save and the load are due in the same one.
    harness.state_mut().password = PasswordState::Unknown;
    press(&mut harness, egui::Key::Enter);

    let requests = asked(&mut harness);

    assert!(
        matches!(requests.first(), Some(UploadRequest::Save { .. })),
        "{requests:?}"
    );
    assert!(
        requests
            .iter()
            .any(|request| matches!(request, UploadRequest::LoadPassword)),
        "asked later: {requests:?}"
    );
}
