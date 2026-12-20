//! The error texts and the form logic, as plain functions.

use rstest::rstest;

use super::*;

fn remote(kind: RemoteErrorKind, detail: &str) -> RemoteError {
    RemoteError::new(kind, detail)
}

#[rstest]
#[case::unreachable_de("de", UploadError::Unreachable { detail: "refused".into() }, "Server nicht erreichbar: refused")]
#[case::unreachable_en("en", UploadError::Unreachable { detail: "refused".into() }, "Server not reachable: refused")]
#[case::timeout_de("de", UploadError::Timeout, "Zeitüberschreitung")]
#[case::timeout_en("en", UploadError::Timeout, "Timed out")]
#[case::login_de(
    "de",
    UploadError::LoginRefused,
    "Anmeldung abgelehnt: Benutzer oder Passwort falsch"
)]
#[case::login_en("en", UploadError::LoginRefused, "Login refused: user or password wrong")]
#[case::denied_de(
    "de",
    UploadError::Folder { path: "/html".into(), source: remote(RemoteErrorKind::PermissionDenied, "no way") },
    "Keine Schreibrechte im Ordner /html: no way"
)]
#[case::denied_en(
    "en",
    UploadError::Folder { path: "/html".into(), source: remote(RemoteErrorKind::PermissionDenied, "no way") },
    "No permission to write in /html: no way"
)]
#[case::folder_de(
    "de",
    UploadError::Folder { path: "kalender".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Ordner kalender nicht nutzbar: failure: boom"
)]
#[case::folder_en(
    "en",
    UploadError::Folder { path: "kalender".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Cannot use folder kalender: failure: boom"
)]
#[case::denied_in_the_login_folder_de(
    "de",
    UploadError::Folder { path: ".".into(), source: remote(RemoteErrorKind::PermissionDenied, "no way") },
    "Keine Schreibrechte im Anmeldeordner: no way"
)]
#[case::denied_in_the_login_folder_en(
    "en",
    UploadError::Folder { path: ".".into(), source: remote(RemoteErrorKind::PermissionDenied, "no way") },
    "No permission to write in the login folder: no way"
)]
#[case::unusable_login_folder_de(
    "de",
    UploadError::Folder { path: ".".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Anmeldeordner nicht nutzbar: failure: boom"
)]
#[case::unusable_login_folder_en(
    "en",
    UploadError::Folder { path: ".".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Cannot use the login folder: failure: boom"
)]
#[case::a_folder_named_with_a_dot_inside_is_a_folder(
    "en",
    UploadError::Folder { path: "./a".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Cannot use folder ./a: failure: boom"
)]
#[case::a_repeated_detail_shows_once(
    "en",
    UploadError::Folder { path: "/html".into(), source: remote(RemoteErrorKind::PermissionDenied, "Permission denied: Permission denied") },
    "No permission to write in /html: Permission denied"
)]
#[case::a_repeated_detail_of_another_error_shows_once(
    "en",
    UploadError::Unreachable { detail: "refused: refused".into() },
    "Server not reachable: refused"
)]
#[case::a_detail_with_two_different_parts_stays(
    "en",
    UploadError::Unreachable { detail: "refused: by peer".into() },
    "Server not reachable: refused: by peer"
)]
#[case::a_detail_repeating_only_its_start_stays(
    "en",
    UploadError::Unreachable { detail: "refused: refused by peer".into() },
    "Server not reachable: refused: refused by peer"
)]
#[case::a_repeated_detail_of_a_file_error_shows_once(
    "en",
    UploadError::File { name: "a.ics".into(), source: remote(RemoteErrorKind::Failure, "Failure: Failure") },
    "File a.ics not uploaded: failure: Failure"
)]
#[case::a_repeated_detail_of_a_folder_error_shows_once(
    "en",
    UploadError::Folder { path: "kalender".into(), source: remote(RemoteErrorKind::Failure, "Failure: Failure") },
    "Cannot use folder kalender: failure: Failure"
)]
#[case::file_de(
    "de",
    UploadError::File { name: "a.ics".into(), source: remote(RemoteErrorKind::Failure, "boom") },
    "Datei a.ics nicht hochgeladen: failure: boom"
)]
#[case::file_en(
    "en",
    UploadError::File { name: "a.ics".into(), source: remote(RemoteErrorKind::Disconnected, "gone") },
    "File a.ics not uploaded: disconnected: gone"
)]
#[case::local_de(
    "de",
    UploadError::Local { path: "/x/a.ics".into(), source: std::io::Error::other("bad") },
    "Lokale Datei nicht lesbar: /x/a.ics: bad"
)]
#[case::local_en(
    "en",
    UploadError::Local { path: "/x/a.ics".into(), source: std::io::Error::other("bad") },
    "Local file not readable: /x/a.ics: bad"
)]
#[case::other_de("de", UploadError::Other { detail: "odd".into() }, "Fehler: odd")]
#[case::other_en("en", UploadError::Other { detail: "odd".into() }, "Error: odd")]
#[case::other_without_detail("en", UploadError::Other { detail: String::new() }, "Error")]
fn an_error_reads_as_a_sentence_and_its_detail(#[case] locale: &str, #[case] error: UploadError, #[case] text: &str) {
    rust_i18n::set_locale(locale);

    assert_eq!(error_text(&error), text);
}

#[test]
fn the_key_errors_read_as_the_first_line_of_their_prompt() {
    rust_i18n::set_locale("de");
    let known = key('a');

    let unknown = error_text(&UploadError::KeyUnknown(Box::new(known.clone())));
    let changed = error_text(&UploadError::KeyChanged {
        trusted: Box::new(known.clone()),
        offered: Box::new(known.clone()),
    });

    assert_eq!(
        unknown,
        format!("Neuer Server-Schlüssel (ssh-ed25519): {}", known.fingerprint)
    );
    assert_eq!(
        changed,
        format!(
            "Der Schlüssel des Servers hat sich geändert. Bisher: {0} Jetzt: {0}",
            known.fingerprint
        )
    );
}

fn filled(f: impl FnOnce(&mut UploadForm)) -> Problems {
    let mut form = UploadForm::from_settings(&saved());
    f(&mut form);
    form.problems(PasswordState::Known(Some(Where::Keychain)))
}

#[rstest]
#[case::complete(|_: &mut UploadForm| {}, Problems::default())]
#[case::host_empty(|f: &mut UploadForm| f.host.clear(), Problems { host: true, ..Problems::default() })]
#[case::host_blank(|f: &mut UploadForm| f.host = "  ".into(), Problems { host: true, ..Problems::default() })]
#[case::user_empty(|f: &mut UploadForm| f.user.clear(), Problems { user: true, ..Problems::default() })]
#[case::port_empty(|f: &mut UploadForm| f.port.clear(), Problems { port: true, ..Problems::default() })]
#[case::port_zero(|f: &mut UploadForm| f.port = "0".into(), Problems { port: true, ..Problems::default() })]
#[case::port_too_big(|f: &mut UploadForm| f.port = "65536".into(), Problems { port: true, ..Problems::default() })]
#[case::port_biggest(|f: &mut UploadForm| f.port = "65535".into(), Problems::default())]
fn the_fields_name_what_is_wrong(#[case] edit: fn(&mut UploadForm), #[case] expected: Problems) {
    assert_eq!(filled(edit), expected);
}

#[test]
fn a_password_is_missing_only_when_none_is_stored_and_none_typed() {
    let mut form = UploadForm::from_settings(&saved());

    assert!(
        form.problems(PasswordState::Known(None)).password,
        "none stored, none typed"
    );
    assert!(
        !form.problems(PasswordState::Known(Some(Where::File))).password,
        "stored"
    );
    assert!(!form.problems(PasswordState::Unknown).password, "not loaded");
    assert!(!form.problems(PasswordState::Loading).password, "loading");
    form.password = "typed".into();
    assert!(!form.problems(PasswordState::Known(None)).password, "typed");
}

#[test]
fn the_form_makes_the_settings_from_the_saved_ones_edited_with_its_fields() {
    let mut form = UploadForm::from_settings(&saved());
    form.enabled = false;
    form.host = " other.example.de ".into();
    form.port = "2200".into();
    form.user = "anna".into();
    form.folder = "/html".into();

    let made = form.settings(&saved());

    assert_eq!(
        (
            made.enabled,
            made.host.as_str(),
            made.port,
            made.user.as_str(),
            made.folder.as_str()
        ),
        (false, "other.example.de", 2200, "anna", "/html")
    );
}

#[test]
fn an_invalid_port_keeps_the_saved_one() {
    let mut form = UploadForm::from_settings(&saved());
    form.port = "0".into();

    assert_eq!(form.settings(&saved()).port, 2222);
}

#[test]
fn the_trusted_key_stays_for_the_same_server_and_goes_with_another_host() {
    let mut trusted = saved();
    trusted.trust(key('a'));
    let mut form = UploadForm::from_settings(&trusted);

    assert!(form.settings(&trusted).trusted().is_some(), "same server");
    form.host = "ssh.other.de".into();
    assert!(form.settings(&trusted).trusted().is_none(), "another host");
}

#[test]
fn the_server_is_the_trimmed_host_and_the_port_while_both_are_valid() {
    let mut form = UploadForm::from_settings(&saved());
    form.host = " ssh.example.de ".into();
    assert_eq!(form.server(), Some(("ssh.example.de".to_owned(), 2222)));

    form.port = "0".into();
    assert_eq!(form.server(), None, "port");
    form.port = "22".into();
    form.host.clear();
    assert_eq!(form.server(), None, "host");
}

#[test]
fn the_form_follows_the_settings_it_started_from_and_no_others() {
    let form = UploadForm::from_settings(&saved());
    let mut moved = saved();
    moved.user = "anna".into();

    assert!(form.follows(&saved()));
    assert!(!form.follows(&moved));
}

#[test]
fn no_text_of_the_form_shows_the_typed_password() {
    let mut form = UploadForm::from_settings(&saved());
    form.password = "hunter2-secret".into();

    let shown = format!("{form:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    // It shows the other fields: the password is left out on purpose, not the whole text.
    assert!(shown.contains("ssh.example.de"), "{shown}");
}
