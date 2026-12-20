//! The tab's request to load the stored password (ADR 0027): it starts the load on the thread of its own, whatever the
//! saved upload says, and the answer sets what the tab knows.

use super::super::upload_wiring::{LoadFn, PasswordLoad};
use super::super::website_status::LastUpload;
use super::super::*;
use super::common::*;
use crate::pages::website::{PasswordState, UploadRequest};
use oh3_upload::Password;
use oh3_upload::secret::Where;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

fn off() -> UploadSettings {
    but(trusted_settings(), |settings| settings.enabled = false)
}

/// A load that counts its calls, waits for `gate` and gives `result`.
fn load(result: fn() -> PasswordLoad, gate: &Arc<Gate>, calls: &Arc<AtomicUsize>) -> LoadFn {
    let (gate, calls) = (Arc::clone(gate), Arc::clone(calls));
    Arc::new(move || {
        calls.fetch_add(1, Ordering::SeqCst);
        gate.pass();
        result()
    })
}

#[allow(clippy::unnecessary_wraps)]
fn found() -> PasswordLoad {
    Ok(Some((Password::new(OLD.to_owned()), Where::Keychain)))
}

/// Waits for the load's notify and takes its answer in, as the next frame does.
fn loaded(app: &mut OH3App, signals: &mpsc::Receiver<()>) {
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "the load's notify");
    app.apply_password_load();
}

#[test]
fn a_load_request_starts_the_load_with_the_saved_upload_off_and_the_answer_only_sets_the_state() {
    let (gate, calls) = (Gate::new(false), Arc::new(AtomicUsize::new(0)));
    let (mut app, thread) = app(off(), None);
    app.upload.load = load(found, &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);

    assert_eq!(app.upload_view().password, PasswordState::Loading);
    gate.open();
    loaded(&mut app, &signals);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(app.upload_view().password, PasswordState::Known(Some(Where::Keychain)));
    assert_eq!(memory(&app), Some(OLD));
    assert_eq!(set_uploads(&thread), vec![], "the saved upload is off");
    assert_eq!(app.website.status.upload, None);
}

#[test]
fn the_answer_sends_the_upload_when_the_saved_one_is_on_and_complete() {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, thread) = app(trusted_settings(), None);
    app.upload.load = load(found, &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    loaded(&mut app, &signals);

    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
}

#[test]
fn a_second_load_request_while_one_runs_is_ignored() {
    let (gate, calls) = (Gate::new(false), Arc::new(AtomicUsize::new(0)));
    let (mut app, _thread) = app(off(), None);
    app.upload.load = load(found, &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    let _ignored = ask(&mut app, UploadRequest::LoadPassword);
    gate.open();
    loaded(&mut app, &signals);

    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(app.upload_view().password, PasswordState::Known(Some(Where::Keychain)));
}

#[rstest::rstest]
#[case::password_in_memory(Some(OLD))]
#[case::none_stored_by_an_earlier_load(None)]
fn a_load_request_is_ignored_once_the_password_is_known(#[case] stored: Option<&str>) {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, _thread) = app(off(), stored);
    if stored.is_none() {
        app.upload.password_state = PasswordState::Known(None);
    }
    app.upload.load = load(found, &gate, &calls);

    let _signals = ask(&mut app, UploadRequest::LoadPassword);

    assert!(app.upload.loading.is_none());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn an_answer_of_none_stored_is_known() {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, _thread) = app(off(), None);
    app.upload.load = load(|| Ok(None), &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    loaded(&mut app, &signals);

    assert_eq!(app.upload_view().password, PasswordState::Known(None));
    assert_eq!(memory(&app), None);
}

#[test]
fn an_unreadable_password_is_known_as_none_so_that_the_tab_does_not_ask_again() {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, _thread) = app(off(), None);
    app.upload.load = load(|| Err(dismissed()), &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    loaded(&mut app, &signals);

    assert_eq!(app.upload_view().password, PasswordState::Known(None));
    assert_eq!(
        app.website.status.upload,
        Some(LastUpload::PasswordUnreadable(dismissed()))
    );
}

#[test]
fn an_app_started_with_the_upload_off_saves_with_the_password_the_tab_had_loaded() {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, thread) = app(off(), None);
    app.upload.load = load(found, &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    loaded(&mut app, &signals);
    let _save = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(set_uploads(&thread), vec![Some(config(OLD, true))]);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "no second load");
}

#[test]
fn a_save_while_the_tab_loads_waits_for_that_load_and_starts_none_of_its_own() {
    let (gate, calls) = (Gate::new(false), Arc::new(AtomicUsize::new(0)));
    let (mut app, thread) = app(off(), None);
    app.upload.load = load(found, &gate, &calls);

    let signals = ask(&mut app, UploadRequest::LoadPassword);
    let _save = ask(&mut app, save(trusted_settings(), None));
    gate.open();
    loaded(&mut app, &signals);

    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(set_uploads(&thread), vec![None, Some(config(OLD, true))]);
}

#[test]
fn a_load_that_ends_without_an_answer_is_known_as_none_and_says_so() {
    let (gate, calls) = (Gate::new(true), Arc::new(AtomicUsize::new(0)));
    let (mut app, _thread) = app(off(), None);
    app.upload.load = load(|| panic!("the keychain crashed"), &gate, &calls);

    let _signals = ask(&mut app, UploadRequest::LoadPassword);
    // The panicked thread gives no answer and no notify: poll with a deadline.
    let deadline = std::time::Instant::now() + DEADLINE;
    while app.upload.loading.is_some() {
        assert!(std::time::Instant::now() < deadline, "the load's end was never seen");
        app.apply_password_load();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    assert_eq!(app.upload_view().password, PasswordState::Known(None));
    assert_eq!(app.website.status.upload, Some(LastUpload::PasswordLoadEnded));
}

#[rstest::rstest]
#[case::no_password(LastUpload::NoPassword)]
#[case::unreadable(LastUpload::PasswordUnreadable(dismissed()))]
#[case::load_ended(LastUpload::PasswordLoadEnded)]
#[case::off(LastUpload::Off)]
fn a_password_status_does_not_survive_a_save_that_sends_the_upload(#[case] status: LastUpload) {
    let gate = Gate::new(true);
    let (save_password, _calls) = saver(kept_in_keychain, &gate);
    let (mut app, thread) = app(trusted_settings(), None);
    app.upload.save_password = save_password;
    app.upload.password_state = PasswordState::Known(None);
    app.website.status.upload = Some(status);

    let signals = ask(&mut app, save(trusted_settings(), Some(NEW)));
    answered(&mut app, &signals);

    assert_eq!(set_uploads(&thread), vec![Some(config(NEW, true))]);
    assert_eq!(app.website.status.upload, None);
}

#[test]
fn the_last_upload_result_survives_a_config_that_is_sent() {
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    let at = jiff::civil::date(2026, 12, 20)
        .at(14, 3, 0, 0)
        .in_tz("Europe/Berlin")
        .unwrap();
    app.website.status.upload = Some(LastUpload::Done { at: at.clone() });

    let _signals = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(app.website.status.upload, Some(LastUpload::Done { at }));
}
