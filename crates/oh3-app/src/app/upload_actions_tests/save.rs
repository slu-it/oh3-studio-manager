//! Saving the settings and the password.

use super::super::website_status::LastUpload;
use super::super::*;
use super::common::*;
use crate::pages::website::{PasswordState, TestResult, TestState};
use oh3_upload::Password;
use oh3_upload::secret::Where;
use rstest::rstest;
use std::sync::{Arc, mpsc};
// Save

#[rstest]
#[case::keychain(Where::Keychain)]
#[case::file(Where::File)]
fn a_typed_password_is_stored_off_the_ui_thread_and_the_website_thread_gets_it_after_the_answer(#[case] place: Where) {
    let gate = Gate::new(false);
    let (save_password, calls) = saver(
        if place == Where::Keychain {
            kept_in_keychain
        } else {
            || Ok(Where::File)
        },
        &gate,
    );
    let (mut app, thread) = app(UploadSettings::default(), None);
    app.upload.save_password = save_password;

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));

    assert_eq!(shown(app.upload_view().save), "Saving");
    assert_eq!(set_uploads(&thread), vec![], "not before the answer");
    gate.open();
    answered(&mut app, &signals);
    assert_eq!(*calls.lock().unwrap(), [NEW]);
    assert_eq!(set_uploads(&thread), vec![Some(config(NEW, true))]);
    assert_eq!(shown(app.upload_view().save), "Saved");
    assert_eq!(app.upload_view().password, PasswordState::Known(Some(place)));
    assert_eq!(memory(&app), Some(NEW));
    assert_eq!(app.upload_view().settings, &trusted_settings());
}

#[test]
fn the_settings_are_kept_at_once_while_the_password_is_stored() {
    let gate = Gate::new(false);
    let (save_password, _calls) = saver(kept_in_keychain, &gate);
    let (mut app, _thread) = app(UploadSettings::default(), None);
    app.upload.save_password = save_password;

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));

    assert_eq!(app.upload.settings, trusted_settings());
    gate.open();
    answered(&mut app, &signals);
}

#[test]
fn without_a_typed_password_the_old_one_is_used_and_nothing_is_stored() {
    let gate = Gate::new(true);
    let (save_password, calls) = saver(kept_in_keychain, &gate);
    let (mut app, thread) = app(UploadSettings::default(), Some(OLD));
    app.upload.save_password = save_password;

    let _signals = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))], "at once");
    assert_eq!(*calls.lock().unwrap(), Vec::<String>::new());
    assert_eq!(shown(app.upload_view().save), "Idle");
    assert_eq!(memory(&app), Some(OLD));
}

#[test]
fn a_failed_save_says_so_keeps_the_settings_and_the_old_password() {
    let gate = Gate::new(true);
    let (save_password, calls) = saver(refused, &gate);
    let (mut app, thread) = app(UploadSettings::default(), Some(OLD));
    app.upload.save_password = save_password;

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));
    answered(&mut app, &signals);

    assert_eq!(*calls.lock().unwrap(), [NEW]);
    assert_eq!(shown(app.upload_view().save), format!("Failed({:?})", dismissed()));
    assert_eq!(app.upload.settings, trusted_settings());
    assert_eq!(memory(&app), Some(OLD));
    assert_eq!(app.upload.password_state, PasswordState::Known(Some(Where::Keychain)));
    // The saved settings reach the thread, with the password that is stored.
    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
}

#[test]
fn saving_with_the_upload_off_sends_none_and_shows_it_off() {
    let (mut app, thread) = app(trusted_settings(), Some(OLD));

    let _signals = ask(&mut app, save(but(trusted_settings(), |s| s.enabled = false), None));

    assert_eq!(set_uploads(&thread), vec![None]);
    assert_eq!(app.website.status.upload, Some(LastUpload::Off));
}

#[test]
fn a_second_save_while_one_runs_is_ignored() {
    let gate = Gate::new(false);
    let (save_password, calls) = saver(kept_in_keychain, &gate);
    let (mut app, thread) = app(UploadSettings::default(), None);
    app.upload.save_password = save_password;

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));
    let second = but(trusted_settings(), |s| s.user = "other".to_owned());
    let _ignored = ask(&mut app, save(second, Some("zweites-789")));
    assert_eq!(shown(app.upload_view().save), "Saving");
    gate.open();
    answered(&mut app, &signals);

    assert_eq!(*calls.lock().unwrap(), [NEW]);
    assert_eq!(app.upload.settings, trusted_settings());
    assert_eq!(memory(&app), Some(NEW));
    assert_eq!(set_uploads(&thread), vec![Some(config(NEW, true))]);
}

#[rstest]
#[case::host(|s: &mut UploadSettings| s.host = "other.example.de".to_owned())]
#[case::port(|s: &mut UploadSettings| s.port = 22)]
fn a_changed_host_or_port_drops_the_trusted_key(#[case] change: fn(&mut UploadSettings)) {
    let (mut app, thread) = app(trusted_settings(), Some(OLD));

    let _signals = ask(&mut app, save(but(trusted_settings(), change), None));

    assert_eq!(app.upload.settings.trusted(), None);
    let sent = set_uploads(&thread);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].as_ref().map(|config| config.trusted.clone()), Some(None));
}

#[rstest]
#[case::host(|s: &mut UploadSettings| s.host = "other.example.de".to_owned(), |s: &mut UploadSettings| s.host = "sftp.example.de".to_owned())]
#[case::port(|s: &mut UploadSettings| s.port = 22, |s: &mut UploadSettings| s.port = 2222)]
fn saving_another_server_and_then_the_first_again_does_not_bring_the_key_back(
    #[case] away: fn(&mut UploadSettings),
    #[case] back: fn(&mut UploadSettings),
) {
    let (mut app, thread) = app(trusted_settings(), Some(OLD));

    // The tab's copy of the settings is made from what the app has saved.
    let first = but(app.upload.settings.clone(), away);
    let _first = ask(&mut app, save(first, None));
    let second = but(app.upload.settings.clone(), back);
    let _second = ask(&mut app, save(second, None));

    assert_eq!(app.upload.settings.trusted(), None);
    let sent = set_uploads(&thread);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].as_ref().map(|config| config.trusted.clone()), Some(None));
}

#[test]
fn a_save_clears_the_test_result() {
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test = TestState::Done(sftp(), TestResult::NoPassword);

    let _signals = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(outcome(app.upload_view().test), "Idle");
}

/// A password load that answers [`OLD`] in the keychain once `gate` is open.
fn held_load(gate: &Arc<Gate>) -> impl FnOnce() -> super::super::upload_wiring::PasswordLoad + Send + 'static {
    let gate = Arc::clone(gate);
    move || {
        gate.pass();
        Ok(Some((Password::new(OLD.to_owned()), Where::Keychain)))
    }
}

#[test]
fn a_saved_password_wins_over_a_start_up_load_that_still_runs() {
    let (load_gate, save_gate) = (Gate::new(false), Gate::new(true));
    let (save_password, _calls) = saver(kept_in_keychain, &save_gate);
    let (mut app, thread) = app(trusted_settings(), None);
    app.upload.save_password = save_password;
    let (loaded, loads) = mpsc::channel();
    app.load_password(held_load(&load_gate), move || {
        let _ = loaded.send(());
    });

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));
    answered(&mut app, &signals);
    load_gate.open();
    assert_eq!(loads.recv_timeout(DEADLINE), Ok(()), "the load ended");
    app.apply_password_load();

    assert_eq!(memory(&app), Some(NEW));
    assert_eq!(set_uploads(&thread), vec![Some(config(NEW, true))]);
}

#[test]
fn a_save_whose_thread_panics_says_so_and_keeps_the_old_password() {
    let gate = Gate::new(true);
    let (save_password, _calls) = saver(|| panic!("the save fake panics"), &gate);
    let (mut app, thread) = app(UploadSettings::default(), Some(OLD));
    app.upload.save_password = save_password;

    let _signals = ask(&mut app, save(trusted_settings(), Some(NEW)));
    settled(&mut app, |app| app.upload.saving.is_none());

    assert!(
        shown(app.upload_view().save).starts_with("NotDone("),
        "{:?}",
        app.upload.save
    );
    assert_eq!(memory(&app), Some(OLD));
    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
}

/// A load that counts its calls and finds [`OLD`].
fn counted_load(calls: &Arc<std::sync::atomic::AtomicUsize>) -> super::super::upload_wiring::LoadFn {
    let calls = Arc::clone(calls);
    Arc::new(move || {
        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(Some((Password::new(OLD.to_owned()), Where::Keychain)))
    })
}

#[test]
fn a_save_without_a_password_in_memory_loads_it_and_sends_the_upload_with_the_answer() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (mut app, thread) = app(untrusted_settings(), None);
    app.upload.load = counted_load(&calls);

    let signals = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(
        set_uploads(&thread),
        vec![None],
        "nothing to send until the load answers"
    );
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "the load's notify");
    app.apply_password_load();
    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
    assert_eq!(memory(&app), Some(OLD));
    assert_eq!(app.upload_view().password, PasswordState::Known(Some(Where::Keychain)));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[rstest]
#[case::password_in_memory(Some(OLD), true, false)]
#[case::a_load_runs(None, true, true)]
#[case::upload_off(None, false, false)]
fn a_save_starts_no_load_when_there_is_a_password_a_load_runs_or_the_upload_is_off(
    #[case] stored: Option<&str>,
    #[case] enabled: bool,
    #[case] running: bool,
) {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (mut app, _thread) = app(untrusted_settings(), stored);
    app.upload.load = counted_load(&calls);
    if running {
        // A load whose thread is gone without an answer: a new load would replace it.
        app.upload.loading = Some(mpsc::channel().1);
    }

    let _signals = ask(&mut app, save(but(trusted_settings(), |s| s.enabled = enabled), None));

    match &app.upload.loading {
        None => assert!(!running, "the running load is still there"),
        Some(loading) => assert!(
            running && matches!(loading.try_recv(), Err(mpsc::TryRecvError::Disconnected)),
            "a new load was started"
        ),
    }
}
