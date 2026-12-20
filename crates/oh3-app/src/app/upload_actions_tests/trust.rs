//! Trusting a host key.

use super::super::*;
use super::common::*;
use crate::pages::website::{PendingTrust, TestResult, TestState, UploadRequest};
use oh3_upload::UploadError;
// Trust

#[test]
fn trusting_a_key_for_the_saved_server_saves_it_with_the_settings_and_sends_the_upload() {
    let (mut app, thread) = app(untrusted_settings(), Some(OLD));
    app.upload.test = TestState::Done(sftp(), TestResult::Failed(UploadError::KeyUnknown(Box::new(key(KEY)))));

    let _signals = ask(
        &mut app,
        UploadRequest::Trust {
            key: key(KEY),
            host: "sftp.example.de".to_owned(),
            port: 2222,
        },
    );

    assert_eq!(app.upload.settings.trusted(), Some(&key(KEY)));
    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
    assert_eq!(outcome(app.upload_view().test), "Idle");
    assert!(app.upload.pending_trust.is_none());
    // Saved with the settings.
    let mut storage = oh3_ui::test_support::MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);
    assert_eq!(UploadSettings::load(Some(&storage)).trusted(), Some(&key(KEY)));
}

fn trust_other() -> UploadRequest {
    UploadRequest::Trust {
        key: key(OTHER_KEY),
        host: "other.example.de".to_owned(),
        port: 22,
    }
}

fn pending() -> PendingTrust {
    PendingTrust {
        key: key(OTHER_KEY),
        host: "other.example.de".to_owned(),
        port: 22,
    }
}

#[test]
fn trusting_a_key_for_another_server_keeps_it_pending() {
    let (mut app, thread) = app(trusted_settings(), Some(OLD));
    app.upload.test = TestState::Done(sftp(), TestResult::NoPassword);

    let _signals = ask(&mut app, trust_other());

    assert_eq!(app.upload_view().pending_trust, Some(&pending()));
    assert_eq!(
        app.upload.settings.trusted(),
        Some(&key(KEY)),
        "the saved server's key stays"
    );
    assert_eq!(set_uploads(&thread), vec![], "the website thread is not asked");
    assert_eq!(outcome(app.upload_view().test), "Idle");
}

#[test]
fn a_pending_trust_is_applied_by_the_save_of_its_server_and_not_by_another() {
    let (mut app, thread) = app(trusted_settings(), Some(OLD));
    let _signals = ask(&mut app, trust_other());
    let elsewhere = |host: &str| {
        but(untrusted_settings(), |s| {
            s.host = host.to_owned();
            s.port = 22;
        })
    };

    let _signals = ask(&mut app, save(elsewhere("third.example.de"), None));
    assert_eq!(app.upload.settings.trusted(), None, "a third server");
    assert_eq!(app.upload_view().pending_trust, Some(&pending()), "still pending");

    let _signals = ask(&mut app, save(elsewhere("other.example.de"), None));
    assert_eq!(app.upload.settings.trusted(), Some(&key(OTHER_KEY)));
    assert!(app.upload_view().pending_trust.is_none());
    let sent = set_uploads(&thread);
    assert_eq!(sent.last().unwrap().as_ref().unwrap().trusted, Some(key(OTHER_KEY)));
}
