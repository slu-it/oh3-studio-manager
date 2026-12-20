//! The connection test.

use super::common::*;
use crate::pages::website::{PendingTrust, TestState, TestedServer, UploadRequest};
use oh3_upload::{TestOutcome, UploadError};
use rstest::rstest;
// Test

#[rstest]
#[case::typed(Some(NEW), Some(OLD), NEW)]
#[case::stored(None, Some(OLD), OLD)]
fn a_test_runs_with_the_fields_and_the_typed_or_else_the_stored_password(
    #[case] typed: Option<&str>,
    #[case] stored: Option<&str>,
    #[case] used: &str,
) {
    let gate = Gate::new(true);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), stored);
    app.upload.test_connection = test_connection;
    // The fields as they stand: not saved.
    let fields = but(trusted_settings(), |s| s.folder = "anders".to_owned());

    let signals = ask(&mut app, test(fields, typed));
    answered(&mut app, &signals);

    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    let (target, password, _, _) = &calls[0];
    assert_eq!(target.folder, "anders");
    assert_eq!(
        (target.host.as_str(), target.port, target.user.as_str()),
        ("sftp.example.de", 2222, "oh3")
    );
    assert_eq!(password, used);
}

#[test]
fn a_test_without_any_password_answers_no_password_at_once_without_a_thread() {
    let gate = Gate::new(true);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), None);
    app.upload.test_connection = test_connection;

    let _signals = ask(&mut app, test(trusted_settings(), None));

    assert_eq!(outcome(app.upload_view().test), "Done(NoPassword)");
    assert!(app.upload.testing.is_none());
    assert_eq!(calls.lock().unwrap().len(), 0);
}

#[test]
fn a_test_runs_on_a_thread_of_its_own_named_for_it() {
    let gate = Gate::new(false);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;

    let signals = ask(&mut app, test(trusted_settings(), None));

    assert_eq!(outcome(app.upload_view().test), "Running");
    gate.open();
    answered(&mut app, &signals);
    assert_eq!(calls.lock().unwrap()[0].3.as_deref(), Some("oh3-upload-test"));
}

#[rstest]
#[case::same_server("sftp.example.de", 2222, Some(KEY))]
#[case::same_server_padded("  sftp.example.de ", 2222, Some(KEY))]
#[case::other_host("other.example.de", 2222, None)]
#[case::other_port("sftp.example.de", 22, None)]
fn a_test_is_given_the_key_trusted_for_its_server_and_no_other(
    #[case] host: &str,
    #[case] port: u16,
    #[case] expected: Option<&str>,
) {
    let gate = Gate::new(true);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    let fields = but(trusted_settings(), |s| {
        s.host = host.to_owned();
        s.port = port;
    });

    let signals = ask(&mut app, test(fields, None));
    answered(&mut app, &signals);

    assert_eq!(calls.lock().unwrap()[0].2, expected.map(key));
}

#[test]
fn a_test_is_given_the_pending_trust_of_its_server() {
    let gate = Gate::new(true);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    app.upload.pending_trust = Some(PendingTrust {
        key: key(OTHER_KEY),
        host: "other.example.de".to_owned(),
        port: 22,
    });
    let elsewhere = |host: &str, port| {
        but(trusted_settings(), |s| {
            s.host = host.to_owned();
            s.port = port;
        })
    };

    for (host, port) in [
        ("other.example.de", 22),
        ("third.example.de", 22),
        ("other.example.de", 2222),
    ] {
        let signals = ask(&mut app, test(elsewhere(host, port), None));
        answered(&mut app, &signals);
    }

    let keys: Vec<_> = calls.lock().unwrap().iter().map(|call| call.2.clone()).collect();
    assert_eq!(keys, [Some(key(OTHER_KEY)), None, None]);
}

#[test]
fn a_second_test_while_one_runs_is_ignored() {
    let gate = Gate::new(false);
    let (test_connection, calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;

    let signals = ask(&mut app, test(trusted_settings(), None));
    let _ignored = ask(
        &mut app,
        test(but(trusted_settings(), |s| s.user = "x".to_owned()), None),
    );
    gate.open();
    answered(&mut app, &signals);

    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.user, "oh3");
}

fn key_unknown() -> Result<TestOutcome, UploadError> {
    Err(UploadError::KeyUnknown(Box::new(key(KEY))))
}

fn login_refused() -> Result<TestOutcome, UploadError> {
    Err(UploadError::LoginRefused)
}

#[allow(clippy::unnecessary_wraps)]
fn folder_missing() -> Result<TestOutcome, UploadError> {
    Ok(TestOutcome::FolderMissing)
}

#[rstest]
#[case::writable(writable, "Done(Reached(Writable))")]
#[case::folder_missing(folder_missing, "Done(Reached(FolderMissing))")]
#[case::key_unknown(key_unknown, &format!("Done(Failed(KeyUnknown({:?})))", key(KEY)))]
#[case::login_refused(login_refused, "Done(Failed(LoginRefused))")]
fn the_result_of_a_test_reaches_the_view(
    #[case] result: fn() -> Result<TestOutcome, UploadError>,
    #[case] shows: &str,
) {
    let gate = Gate::new(true);
    let (test_connection, _calls) = tester(result, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;

    let signals = ask(&mut app, test(trusted_settings(), None));
    answered(&mut app, &signals);

    assert_eq!(outcome(app.upload_view().test), shows);
}

#[test]
fn a_test_whose_thread_panics_says_so() {
    let gate = Gate::new(true);
    let (test_connection, _calls) = tester(|| panic!("the test fake panics"), &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;

    let _signals = ask(&mut app, test(trusted_settings(), None));
    settled(&mut app, |app| app.upload.testing.is_none());

    assert_eq!(
        outcome(app.upload_view().test),
        "Done(Failed(Other { detail: \"the test ended without an answer\" }))"
    );
}

#[test]
fn a_save_while_a_test_runs_leaves_it_running() {
    let gate = Gate::new(false);
    let (test_connection, _calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    let signals = ask(&mut app, test(trusted_settings(), None));

    let _saved = ask(&mut app, save(trusted_settings(), None));

    assert_eq!(outcome(app.upload_view().test), "Running");
    gate.open();
    answered(&mut app, &signals);
    assert_eq!(outcome(app.upload_view().test), "Done(Reached(Writable))");
}

#[test]
fn clearing_forgets_a_finished_result_and_leaves_a_running_test() {
    let gate = Gate::new(false);
    let (test_connection, _calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    let signals = ask(&mut app, test(trusted_settings(), None));

    let _ = ask(&mut app, UploadRequest::ClearTest);
    assert_eq!(outcome(app.upload_view().test), "Running");
    gate.open();
    answered(&mut app, &signals);
    assert_eq!(outcome(app.upload_view().test), "Done(Reached(Writable))");
    let _ = ask(&mut app, UploadRequest::ClearTest);

    assert_eq!(outcome(app.upload_view().test), "Idle");
}

#[rstest]
#[case::with_a_password(Some(OLD))]
#[case::without(None)]
fn a_test_names_the_server_it_tested_while_it_runs_and_when_it_is_done(#[case] stored: Option<&str>) {
    let gate = Gate::new(false);
    let (test_connection, _calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), stored);
    app.upload.test_connection = test_connection;
    let fields = but(trusted_settings(), |s| {
        s.host = " other.example.de ".to_owned();
        s.port = 22;
    });
    let other = TestedServer {
        host: "other.example.de".to_owned(),
        port: 22,
    };

    let signals = ask(&mut app, test(fields, None));
    if stored.is_some() {
        assert!(matches!(app.upload_view().test, TestState::Running));
        assert_eq!(app.upload.testing.as_ref().map(|testing| &testing.server), Some(&other));
        gate.open();
        answered(&mut app, &signals);
    }

    assert!(matches!(app.upload_view().test, TestState::Done(server, _) if *server == other));
}
