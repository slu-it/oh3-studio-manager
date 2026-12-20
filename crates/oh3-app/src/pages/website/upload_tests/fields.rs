//! The section's checkbox and fields: what shows, the hints and the problems.

use rstest::rstest;

use super::*;

#[test]
fn the_fields_show_only_while_the_box_is_ticked_and_save_stays() {
    let mut harness = tab("de", UploadSettings::default());

    harness.get_by_role_and_label(Role::Label, "Hochladen (SFTP)");
    assert!(!has(&harness, Role::TextInput, "Server"));
    assert!(!has(&harness, Role::Button, "Verbindung testen"));
    harness.get_by_role_and_label(Role::Button, "Speichern");

    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();
    for field in ["Server", "Port", "Benutzer", "Ordner"] {
        harness.get_by_role_and_label(Role::TextInput, field);
    }
    harness.get_by_role_and_label(Role::PasswordInput, "Passwort");
    harness.get_by_role_and_label(Role::Button, "Verbindung testen");

    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();
    assert!(!has(&harness, Role::TextInput, "Server"));
    assert!(!has(&harness, Role::Button, "Verbindung testen"));
    harness.get_by_role_and_label(Role::Button, "Speichern");
}

#[test]
fn the_english_labels() {
    let harness = tab("en", on());

    harness.get_by_role_and_label(Role::Label, "Upload (SFTP)");
    harness.get_by_role_and_label(Role::CheckBox, "Upload to a server (SFTP)");
    for field in ["Server", "Port", "User", "Folder"] {
        harness.get_by_role_and_label(Role::TextInput, field);
    }
    harness.get_by_role_and_label(Role::PasswordInput, "Password");
    harness.get_by_role_and_label(Role::Button, "Save");
    harness.get_by_role_and_label(Role::Button, "Test connection");
}

#[test]
fn the_section_comes_after_the_hint_and_before_the_list_of_files() {
    let harness = tab("de", on());
    let top = |text: &str| harness.get_by_role_and_label(Role::Label, text).rect().min.y;

    let hint = top("Änderungen erscheinen 3 Minuten nach der letzten Änderung in den Dateien.");
    let heading = top("Hochladen (SFTP)");
    // The first of them: a list drawn before the section would be found first.
    let files = harness
        .get_all_by_role_and_label(Role::Label, "Dateien je Studio")
        .next()
        .unwrap()
        .rect()
        .min
        .y;
    assert!(hint < heading && heading < files, "{hint} {heading} {files}");
}

#[test]
fn the_fields_start_from_the_saved_settings() {
    let harness = tab("de", on());

    assert_eq!(input(&harness, "Server"), "ssh.example.de");
    assert_eq!(input(&harness, "Port"), "2222");
    assert_eq!(input(&harness, "Benutzer"), "stefan");
    assert_eq!(input(&harness, "Ordner"), "kalender");
    let ticked = harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .accesskit_node()
        .toggled();
    assert_eq!(ticked, Some(egui::accesskit::Toggled::True));
}

#[rstest]
#[case::de("de", "Passwort", "gespeichert", "Ordner", "Anmeldeordner")]
#[case::en("en", "Password", "saved", "Folder", "login folder")]
fn the_hints_name_the_stored_password_and_the_fallback_folder(
    #[case] locale: &str,
    #[case] password: &str,
    #[case] stored: &str,
    #[case] folder: &str,
    #[case] fallback: &str,
) {
    let mut settings = on();
    settings.folder.clear();
    let harness = tab(locale, settings);

    assert_eq!(placeholder(&harness, password).as_deref(), Some(stored));
    assert_eq!(placeholder(&harness, folder).as_deref(), Some(fallback));
}

#[test]
fn the_password_field_has_no_hint_while_none_is_stored_and_the_host_field_shows_an_example() {
    let mut settings = on();
    settings.host.clear();
    let mut harness = tab("de", settings);
    change(&mut harness, |fixture| fixture.password = PasswordState::Known(None));

    assert_eq!(placeholder(&harness, "Passwort"), None);
    assert_eq!(placeholder(&harness, "Server").as_deref(), Some("z. B. ssh.example.de"));
}

#[rstest]
#[case::de(
    "de",
    "Leer: der Ordner nach der Anmeldung. Ein Ordner wie „kalender“ liegt darin, „/html/kalender“ ist absolut."
)]
#[case::en(
    "en",
    "Empty: the folder you land in after login. A folder like \"kalender\" lies inside it, \
     \"/html/kalender\" is absolute."
)]
fn the_folder_field_explains_its_empty_value_in_a_weak_line(#[case] locale: &str, #[case] text: &str) {
    let harness = tab(locale, on());

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    assert_eq!(text_color(&harness, text), weak);
}

#[test]
fn the_port_takes_digits_only() {
    let mut harness = tab("de", on());

    type_into(&mut harness, "Port", "a-4b");
    harness.run();

    assert_eq!(input(&harness, "Port"), "22224");
}

#[rstest]
#[case::host_de("de", "Server", "Bitte einen Server angeben.")]
#[case::host_en("en", "Server", "Please enter a server.")]
#[case::user_de("de", "Benutzer", "Bitte einen Benutzer angeben.")]
#[case::user_en("en", "User", "Please enter a user.")]
#[case::port_de("de", "Port", "Port von 1 bis 65535.")]
#[case::port_en("en", "Port", "Port 1 to 65535.")]
fn an_edited_field_that_is_emptied_shows_its_problem_in_the_error_colour(
    #[case] locale: &str,
    #[case] field: &str,
    #[case] message: &str,
) {
    let mut harness = tab(locale, on());
    assert!(!label_exists(&harness, message), "not before an edit");

    harness.get_by_role_and_label(Role::TextInput, field).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    press(&mut harness, egui::Key::Backspace);

    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&harness, message), error);
}

#[rstest]
#[case::de("de", "Bitte ein Passwort angeben.")]
#[case::en("en", "Please enter a password.")]
fn a_missing_password_is_named_once_the_field_was_left(#[case] locale: &str, #[case] message: &str) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.password = PasswordState::Known(None));
    assert!(!label_exists(&harness, message), "not before the field was visited");
    let name = if locale == "de" { "Passwort" } else { "Password" };

    harness.get_by_role_and_label(Role::PasswordInput, name).focus();
    harness.run();
    press(&mut harness, egui::Key::Tab);

    harness.get_by_role_and_label(Role::Label, message);
    type_text_in_focus_of(&mut harness, name, "x");
    assert!(!label_exists(&harness, message), "typed");
}

fn type_text_in_focus_of(harness: &mut TabHarness, label: &str, text: &str) {
    harness.get_by_role_and_label(Role::PasswordInput, label).focus();
    harness.run();
    type_text_in_focus(harness, text);
}

#[test]
fn a_fresh_form_with_a_stored_password_and_complete_settings_shows_no_problem() {
    let harness = tab("de", on());

    for message in [
        "Bitte einen Server angeben.",
        "Bitte einen Benutzer angeben.",
        "Port von 1 bis 65535.",
        "Bitte ein Passwort angeben.",
    ] {
        assert!(!label_exists(&harness, message), "{message}");
    }
    assert!(!disabled(&harness, "Speichern"));
    assert!(!disabled(&harness, "Verbindung testen"));
}

#[test]
fn both_buttons_are_disabled_while_a_field_is_invalid_with_the_box_ticked() {
    let mut harness = tab("de", on());

    harness.get_by_role_and_label(Role::TextInput, "Benutzer").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    press(&mut harness, egui::Key::Backspace);

    assert!(disabled(&harness, "Speichern"));
    assert!(disabled(&harness, "Verbindung testen"));
}

#[test]
fn an_untouched_empty_form_is_invalid_too_so_the_buttons_are_disabled() {
    let mut settings = on();
    settings.host.clear();
    let harness = tab("de", settings);

    assert!(disabled(&harness, "Speichern"));
    assert!(disabled(&harness, "Verbindung testen"));
    // But no problem is named before the user touched the field.
    assert!(!label_exists(&harness, "Bitte einen Server angeben."));
}

#[test]
fn untouched_invalid_port_and_user_name_no_problem_either() {
    let mut settings = on();
    settings.port = 0;
    settings.user.clear();
    let harness = tab("de", settings);

    assert!(disabled(&harness, "Speichern"));
    assert!(!label_exists(&harness, "Port von 1 bis 65535."));
    assert!(!label_exists(&harness, "Bitte einen Benutzer angeben."));
}

#[test]
fn a_touched_field_without_a_problem_names_none() {
    let mut harness = tab("de", on());

    type_into(&mut harness, "Server", "x");
    type_into(&mut harness, "Port", "1");
    type_into(&mut harness, "Benutzer", "x");
    type_into(&mut harness, "Ordner", "x");

    for message in [
        "Bitte einen Server angeben.",
        "Port von 1 bis 65535.",
        "Bitte einen Benutzer angeben.",
    ] {
        assert!(!label_exists(&harness, message), "{message}");
    }
}

#[test]
fn saving_off_is_possible_with_incomplete_fields() {
    let mut settings = on();
    settings.host.clear();
    let mut harness = tab("de", settings);
    assert!(disabled(&harness, "Speichern"), "ticked and incomplete");

    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();

    assert!(!disabled(&harness, "Speichern"));
    click(&mut harness, "Speichern");

    let requests = asked(&mut harness);
    assert!(matches!(requests.as_slice(), [UploadRequest::Save { settings, .. }] if !settings.enabled));
}
