//! The key prompts and the pending-trust note.

use rstest::rstest;

use super::*;

#[test]
fn an_unknown_key_shows_its_fingerprint_a_note_and_a_button_that_trusts_it_for_the_tested_server() {
    let mut harness = tab("de", on());
    let a = key('a');
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyUnknown(Box::new(a.clone()))),
        );
    });

    harness.get_by_role_and_label(
        Role::Label,
        &format!("Neuer Server-Schlüssel (ssh-ed25519): {}", a.fingerprint),
    );
    harness.get_by_role_and_label(Role::Label, "Vergleichen Sie ihn mit den Angaben Ihres Anbieters.");
    click(&mut harness, "Schlüssel vertrauen");

    let requests = asked(&mut harness);
    let [UploadRequest::Trust { key, host, port }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!((key, host.as_str(), *port), (&a, "tested.example.de", 2200));
}

#[test]
fn a_changed_key_shows_both_fingerprints_in_the_error_colour_and_trusts_the_new_one() {
    let mut harness = tab("en", on());
    let (a, b) = (key('a'), key('b'));
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyChanged {
                trusted: Box::new(a.clone()),
                offered: Box::new(b.clone()),
            }),
        );
    });

    let text = format!(
        "The server's key has changed. Before: {} Now: {}",
        a.fingerprint, b.fingerprint
    );
    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&harness, &text), error);
    harness.get_by_role_and_label(Role::Label, "Check this with your host before you trust it.");
    click(&mut harness, "Trust new key");

    let requests = asked(&mut harness);
    let [UploadRequest::Trust { key, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(key, &b);
}

#[test]
fn the_german_changed_key_prompt_and_button() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyChanged {
                trusted: Box::new(key('a')),
                offered: Box::new(key('b')),
            }),
        );
    });

    harness.get_by_role_and_label(
        Role::Label,
        "Prüfen Sie das mit Ihrem Anbieter, bevor Sie ihm vertrauen.",
    );
    harness.get_by_role_and_label(Role::Button, "Neuen Schlüssel vertrauen");
}

#[test]
fn a_key_error_of_the_last_upload_trusts_the_key_for_the_saved_server() {
    let mut harness = tab("de", on());
    let a = key('a');
    change(&mut harness, |fixture| {
        fixture.last = Some(LastUpload::Failed(UploadError::KeyUnknown(Box::new(a.clone()))));
    });

    harness.get_by_role_and_label(
        Role::Label,
        &format!("Neuer Server-Schlüssel (ssh-ed25519): {}", a.fingerprint),
    );
    click(&mut harness, "Schlüssel vertrauen");

    let requests = asked(&mut harness);
    let [UploadRequest::Trust { key, host, port }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!((key, host.as_str(), *port), (&a, "ssh.example.de", 2222));
}

#[test]
fn a_changed_key_of_the_last_upload_offers_the_new_key() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.last = Some(LastUpload::Failed(UploadError::KeyChanged {
            trusted: Box::new(key('a')),
            offered: Box::new(key('b')),
        }));
    });

    click(&mut harness, "Neuen Schlüssel vertrauen");

    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Trust { key: offered, .. }] if *offered == key('b')
    ));
}

#[test]
fn the_key_prompts_of_the_test_and_of_the_upload_have_their_own_buttons() {
    let mut harness = tab("de", on());
    change(&mut harness, |fixture| {
        fixture.test = TestState::Done(
            server(),
            TestResult::Failed(UploadError::KeyUnknown(Box::new(key('a')))),
        );
        fixture.last = Some(LastUpload::Failed(UploadError::KeyUnknown(Box::new(key('b')))));
    });

    assert_eq!(
        harness
            .get_all_by_role_and_label(Role::Button, "Schlüssel vertrauen")
            .count(),
        2
    );
    // The first is the test's: its server is the tested one.
    harness
        .get_all_by_role_and_label(Role::Button, "Schlüssel vertrauen")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert!(matches!(
        asked(&mut harness).as_slice(),
        [UploadRequest::Trust { host, .. }] if host == "tested.example.de"
    ));
}

#[rstest]
#[case::de("de", "Schlüssel vertraut, wird mit „Speichern“ übernommen.")]
#[case::en("en", "Key trusted, saved with \"Save\".")]
fn a_pending_trust_for_the_forms_server_says_it_comes_with_save(#[case] locale: &str, #[case] text: &str) {
    let mut harness = tab(locale, on());
    assert!(!label_exists(&harness, text));

    change(&mut harness, |fixture| {
        fixture.pending = Some(pending("ssh.example.de", 2222));
    });

    harness.get_by_role_and_label(Role::Label, text);
}

#[rstest]
#[case::other_host("other.example.de", 2222)]
#[case::other_port("ssh.example.de", 22)]
fn a_pending_trust_for_another_server_is_not_mentioned(#[case] host: &str, #[case] port: u16) {
    let mut harness = tab("de", on());

    change(&mut harness, |fixture| fixture.pending = Some(pending(host, port)));

    assert!(!label_exists(
        &harness,
        "Schlüssel vertraut, wird mit „Speichern“ übernommen."
    ));
}
