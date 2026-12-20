//! Leaving, reinitialising, the focus, the Tab order, accessibility and wrapping.

use super::*;

#[test]
fn leaving_drops_the_unsaved_edits_and_the_typed_password() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Benutzer", "x");
    type_into(&mut harness, "Passwort", "hunter2-secret");
    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .click();
    harness.run();

    assert!(harness.state_mut().tab.leave(), "there was a form");
    harness.run();

    assert_eq!(input(&harness, "Benutzer"), "stefan");
    assert_eq!(input(&harness, "Passwort"), "");
    click(&mut harness, "Speichern");
    let requests = asked(&mut harness);
    assert!(
        matches!(requests.as_slice(), [UploadRequest::Save { settings, password: None }] if settings.enabled),
        "{requests:?}"
    );
}

#[test]
fn leaving_a_tab_that_never_drew_the_section_has_nothing_to_forget() {
    let mut tab = WebsiteTabState::new(std::path::PathBuf::new(), std::sync::Arc::new(|_: &std::path::Path| {}));

    assert!(!tab.leave());
}

#[test]
fn a_save_the_app_confirmed_starts_the_form_anew_from_the_saved_settings() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Benutzer", "x");
    type_into(&mut harness, "Passwort", "typed");

    change(&mut harness, |fixture| {
        fixture.settings.user = "anna".into();
    });

    assert_eq!(input(&harness, "Benutzer"), "anna");
    assert_eq!(input(&harness, "Passwort"), "");
}

#[test]
fn a_trusted_key_that_changes_the_settings_does_not_drop_the_edits() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Benutzer", "x");

    change(&mut harness, |fixture| fixture.settings.trust(key('a')));

    assert_eq!(input(&harness, "Benutzer"), "stefanx");
}

#[test]
fn save_keeps_the_focus_while_the_fields_above_it_come_and_go() {
    let mut off = on();
    off.enabled = false;
    let mut harness = tab("de", off);
    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();

    // The app confirmed a save that switched the upload on: the fields appear above the button.
    change(&mut harness, |fixture| fixture.settings = on());

    assert!(has(&harness, Role::TextInput, "Server"));
    assert_eq!(focused_name(&harness).as_deref(), Some("Speichern"));
}

#[test]
fn the_focus_stays_on_a_trust_button_while_the_lines_above_change() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyUnknown(Box::new(key('a')))),
        );
    });
    harness
        .get_by_role_and_label(Role::Button, "Schlüssel vertrauen")
        .focus();
    harness.run();

    change(&mut harness, |fixture| fixture.save = SaveState::NotDone("x".into()));

    assert_eq!(focused_name(&harness).as_deref(), Some("Schlüssel vertrauen"));
}

#[test]
fn tab_walks_the_checkbox_the_fields_the_buttons_and_the_trust_button_in_order() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyUnknown(Box::new(key('a')))),
        );
    });
    harness
        .get_by_role_and_label(Role::CheckBox, "Auf einen Server hochladen (SFTP)")
        .focus();
    harness.run();

    let mut seen = vec![focused_name(&harness).unwrap()];
    for _ in 0..8 {
        press(&mut harness, egui::Key::Tab);
        seen.push(focused_name(&harness).unwrap_or_default());
    }

    assert_eq!(
        &seen[..9],
        [
            "Auf einen Server hochladen (SFTP)",
            "Server",
            "Port",
            "Benutzer",
            "Passwort",
            "Ordner",
            "Speichern",
            "Verbindung testen",
            "Schlüssel vertrauen",
        ]
    );
}

#[test]
fn no_node_of_the_tree_holds_the_typed_password() {
    let mut harness = tab("de", on());
    // The field by its label, whatever its role: the search below is what must fail, not the lookup.
    let field = harness
        .get_all_by_label("Passwort")
        .find(|node| node.accesskit_node().role() != Role::Label)
        .unwrap();
    field.focus();
    harness.run();
    harness.event(egui::Event::Text("hunter2-secret".to_owned()));
    harness.run();

    let held: Vec<String> = harness
        .query_all_by(|_| true)
        .flat_map(|node| {
            let node = node.accesskit_node();
            [
                node.label(),
                node.value(),
                node.placeholder().map(str::to_owned),
                node.description(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
        })
        .filter(|text| text.contains("hunter2") || text.contains("secret"))
        .collect();

    assert!(held.is_empty(), "{held:?}");
    // The field has the text, as dots.
    let shown = harness
        .get_all_by_label("Passwort")
        .find(|node| node.accesskit_node().role() != Role::Label)
        .and_then(|node| node.accesskit_node().value())
        .unwrap_or_default();
    assert_ne!(shown, "");
}

#[test]
fn a_long_host_and_a_long_error_wrap_inside_the_window() {
    let mut settings = on();
    settings.host = "h".repeat(60);
    let mut harness = tab("de", settings);
    let long = "x".repeat(40) + " " + &"word ".repeat(40);
    change(&mut harness, |fixture| fixture.save = SaveState::NotDone(long.clone()));

    let field = harness.get_by_role_and_label(Role::TextInput, "Server").rect();
    assert!(field.max.x <= 800.0, "{field:?}");
    let text = format!("Speichern nicht abgeschlossen: {long}");
    let line = harness.get_by_role_and_label(Role::Label, &text).rect();
    assert!(line.max.x <= 800.0, "{line:?}");
    assert!(line.height() > 40.0, "wrapped: {line:?}");
}

#[test]
fn the_tab_s_debug_text_does_not_show_the_typed_password() {
    let mut harness = tab("de", on());
    type_into(&mut harness, "Passwort", "hunter2-secret");

    assert!(!format!("{:?}", harness.state().tab).contains("hunter2"));
}
