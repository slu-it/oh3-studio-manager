//! The lines under the buttons: the save, the test and the last upload.

use rstest::rstest;

use super::*;

#[rstest]
#[case::saved_de("de", SaveState::Saved, "Gespeichert.", false)]
#[case::saved_en("en", SaveState::Saved, "Saved.", false)]
#[case::failed_de(
    "de",
    SaveState::Failed(secret_failure()),
    "Passwort nicht gespeichert: keychain: locked",
    true
)]
#[case::failed_en(
    "en",
    SaveState::Failed(secret_failure()),
    "Password not saved: keychain: locked",
    true
)]
#[case::not_done_de("de", SaveState::NotDone("ended".into()), "Speichern nicht abgeschlossen: ended", true)]
#[case::not_done_en("en", SaveState::NotDone("ended".into()), "Save not finished: ended", true)]
fn the_save_result_has_a_line(#[case] locale: &str, #[case] save: SaveState, #[case] text: &str, #[case] bad: bool) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.save = save);

    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&harness, text) == error, bad, "{text}");
}

#[test]
fn a_save_into_a_file_says_saved_and_warns() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.save = SaveState::Saved;
        fixture.password = PasswordState::Known(Some(Where::File));
    });

    harness.get_by_role_and_label(Role::Label, "Gespeichert.");
    let warn = harness.ctx.global_style().visuals.warn_fg_color;
    let text = "Kein Schlüsselbund gefunden: Das Passwort liegt in einer Datei, die nur Ihr Benutzer lesen kann.";
    assert_eq!(text_color(&harness, text), warn);
}

#[rstest]
#[case::de(
    "de",
    "Kein Schlüsselbund gefunden: Das Passwort liegt in einer Datei, die nur Ihr Benutzer lesen kann."
)]
#[case::en("en", "No keychain found: the password is in a file only your user can read.")]
fn the_file_warning_shows_whenever_the_password_is_in_a_file(#[case] locale: &str, #[case] text: &str) {
    let mut harness = tab(locale, on());
    assert!(!label_exists(&harness, text), "keychain");

    change(&mut harness, |fixture| {
        fixture.password = PasswordState::Known(Some(Where::File));
    });

    harness.get_by_role_and_label(Role::Label, text);
}

#[rstest]
#[case::ok_de("de", TestResult::Reached(TestOutcome::Writable), "Verbindung in Ordnung.")]
#[case::ok_en("en", TestResult::Reached(TestOutcome::Writable), "Connection OK.")]
#[case::missing_de(
    "de",
    TestResult::Reached(TestOutcome::FolderMissing),
    "Verbindung in Ordnung. Der Ordner fehlt und wird beim Hochladen angelegt."
)]
#[case::missing_en(
    "en",
    TestResult::Reached(TestOutcome::FolderMissing),
    "Connection OK. The folder is missing and will be created when uploading."
)]
#[case::no_password_de("de", TestResult::NoPassword, "Kein Passwort.")]
#[case::no_password_en("en", TestResult::NoPassword, "No password.")]
#[case::failed_de("de", TestResult::Failed(UploadError::Timeout), "Zeitüberschreitung")]
#[case::failed_en(
    "en",
    TestResult::Failed(UploadError::LoginRefused),
    "Login refused: user or password wrong"
)]
fn the_test_result_has_a_line(#[case] locale: &str, #[case] result: TestResult, #[case] text: &str) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.test = TestState::Done(server(), result));

    harness.get_by_role_and_label(Role::Label, text);
}

#[test]
fn a_failed_test_is_in_the_error_colour_and_a_good_one_is_not() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(server(), TestResult::Failed(UploadError::Timeout));
    });
    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&harness, "Zeitüberschreitung"), error);

    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(server(), TestResult::Reached(TestOutcome::Writable));
    });
    assert_ne!(text_color(&harness, "Verbindung in Ordnung."), error);
}

#[rstest]
#[case::done_de("de", Some(done()), "Hochgeladen: So., 20.12.2026, 14:03", false)]
#[case::done_en("en", Some(done()), "Uploaded: Sun 20 Dec 2026, 14:03", false)]
#[case::failed_de(
    "de",
    Some(LastUpload::Failed(UploadError::Timeout)),
    "Hochladen fehlgeschlagen: Zeitüberschreitung",
    true
)]
#[case::failed_en(
    "en",
    Some(LastUpload::Failed(UploadError::Timeout)),
    "Upload failed: Timed out",
    true
)]
#[case::no_password_de(
    "de",
    Some(LastUpload::NoPassword),
    "Kein Passwort gespeichert, es wird nichts hochgeladen.",
    false
)]
#[case::no_password_en("en", Some(LastUpload::NoPassword), "No password saved, nothing is uploaded.", false)]
#[case::unreadable_de(
    "de",
    Some(LastUpload::PasswordUnreadable(secret_failure())),
    "Passwort nicht lesbar: keychain: locked",
    true
)]
#[case::unreadable_en(
    "en",
    Some(LastUpload::PasswordUnreadable(secret_failure())),
    "Password not readable: keychain: locked",
    true
)]
#[case::ended_de(
    "de",
    Some(LastUpload::PasswordLoadEnded),
    "Das Passwort konnte nicht geladen werden.",
    true
)]
#[case::ended_en("en", Some(LastUpload::PasswordLoadEnded), "The password could not be loaded.", true)]
fn the_upload_status_has_a_line(
    #[case] locale: &str,
    #[case] last: Option<LastUpload>,
    #[case] text: &str,
    #[case] bad: bool,
) {
    let mut harness = tab(locale, on());
    change(&mut harness, |fixture| fixture.last = last);

    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&harness, text) == error, bad, "{text}");
}

#[test]
fn an_upload_status_of_off_adds_no_label() {
    let mut harness = tab("de", on());
    let before = harness.get_all_by_role(Role::Label).count();

    change(&mut harness, |fixture| fixture.last = Some(LastUpload::Off));

    assert_eq!(harness.get_all_by_role(Role::Label).count(), before);
}

#[test]
fn the_upload_time_is_weak() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| fixture.last = Some(done()));

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    assert_eq!(text_color(&harness, "Hochgeladen: So., 20.12.2026, 14:03"), weak);
}
