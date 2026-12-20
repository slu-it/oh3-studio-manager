//! The buttons and the requests they return.

use rstest::rstest;

use super::*;

#[test]
fn save_returns_the_form_s_values_and_leaves_the_trusted_key_for_the_same_server() {
    let mut trusted = on();
    trusted.trust(key('a'));
    let mut harness = tab("de", trusted);
    type_into(&mut harness, "Benutzer", "x");

    click(&mut harness, "Speichern");

    let requests = asked(&mut harness);
    let [
        UploadRequest::Save {
            settings,
            password: None,
        },
    ] = requests.as_slice()
    else {
        panic!("{requests:?}");
    };
    assert_eq!(settings.user, "stefanx");
    assert_eq!(settings.trusted(), Some(&key('a')));
}

#[test]
fn save_drops_the_trusted_key_for_another_host() {
    let mut trusted = on();
    trusted.trust(key('a'));
    let mut harness = tab("de", trusted);
    type_into(&mut harness, "Server", ".other");

    click(&mut harness, "Speichern");

    let requests = asked(&mut harness);
    let [UploadRequest::Save { settings, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(settings.host, "ssh.example.de.other");
    assert_eq!(settings.trusted(), None);
}

#[test]
fn save_carries_a_typed_password_and_the_field_is_empty_after() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Passwort", "hunter2-secret");

    click(&mut harness, "Speichern");

    let requests = asked(&mut harness);
    let [
        UploadRequest::Save {
            password: Some(password),
            ..
        },
    ] = requests.as_slice()
    else {
        panic!("{requests:?}");
    };
    assert_eq!(password.expose(), "hunter2-secret");
    assert_eq!(input(&harness, "Passwort"), "");
    // The next save keeps the stored password.
    click(&mut harness, "Speichern");
    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Save { password: None, .. }]
    ));
}

#[test]
fn a_password_typed_before_unticking_is_not_sent_with_the_save_of_off() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Passwort", "hunter2-secret");
    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();

    click(&mut harness, "Speichern");

    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Save { password: None, .. }]
    ));
}

#[test]
fn test_returns_the_unsaved_values_and_keeps_the_typed_password() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Ordner", "2");
    type_into(&mut harness, "Passwort", "hunter2-secret");

    click(&mut harness, "Verbindung testen");

    let requests = asked(&mut harness);
    let [
        UploadRequest::Test {
            settings,
            password: Some(password),
        },
    ] = requests.as_slice()
    else {
        panic!("{requests:?}");
    };
    assert_eq!(settings.folder, "kalender2");
    assert_eq!(password.expose(), "hunter2-secret");
    // Not cleared: a save after the test still carries it.
    click(&mut harness, "Speichern");
    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Save { password: Some(_), .. }]
    ));
}

#[test]
fn test_without_a_typed_password_asks_with_none() {
    let mut harness = tab("de", on());

    click(&mut harness, "Verbindung testen");

    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Test { password: None, .. }]
    ));
}

#[rstest]
#[case::de("de", "Wird gespeichert …", "Speichern")]
#[case::en("en", "Saving …", "Save")]
fn while_saving_save_is_disabled_and_says_so(#[case] locale: &str, #[case] saving: &str, #[case] save: &str) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.save = SaveState::Saving);

    assert!(disabled(&harness, saving));
    assert!(!has(&harness, Role::Button, save));
}

#[rstest]
#[case::de("de", "Teste …", "Verbindung testen")]
#[case::en("en", "Testing …", "Test connection")]
fn while_testing_the_test_is_disabled_and_says_so(#[case] locale: &str, #[case] testing: &str, #[case] test: &str) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.test = TestState::Running);

    assert!(disabled(&harness, testing));
    assert!(!has(&harness, Role::Button, test));
    assert!(!disabled(&harness, if locale == "de" { "Speichern" } else { "Save" }));
}

#[test]
fn no_password_is_asked_for_while_a_save_with_the_typed_one_runs() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| fixture.password = PasswordState::Known(None));
    type_into(&mut harness, "Passwort", "hunter2-secret");

    // A mouse press moves the focus to the button first: the password field was left, so it counts as touched.
    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();
    click(&mut harness, "Speichern");
    assert_eq!(asked(&mut harness).len(), 1, "the save was asked");
    change(&mut harness, |fixture| fixture.save = SaveState::Saving);

    assert!(!label_exists(&harness, "Bitte ein Passwort angeben."));
}
