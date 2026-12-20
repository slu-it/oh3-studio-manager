//! What a page reads and asks through its context, and what no `Debug` shows.

use super::super::*;
use super::common::*;
use crate::pages::website::{PasswordState, UploadRequest};
use crate::test_support::test_harness;
use oh3_core::{ConfigTab, Page};
use oh3_upload::secret::Where;
// What the page and the states show

#[test]
fn no_debug_of_a_request_a_view_or_a_state_shows_the_password() {
    let gate = Gate::new(false);
    let (save_password, _calls) = saver(kept_in_keychain, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(SECRET));
    app.upload.save_password = save_password;
    let requests = [
        save(trusted_settings(), Some(SECRET)),
        test(trusted_settings(), Some(SECRET)),
        UploadRequest::Trust {
            key: key(KEY),
            host: "h".to_owned(),
            port: 22,
        },
    ];
    let mut texts: Vec<String> = requests.iter().map(shown).collect();

    let signals = ask(&mut app, save(trusted_settings(), Some(SECRET)));
    texts.push(shown(&app.upload_view()));
    texts.push(shown(&app.upload.save));
    texts.push(shown(&app.upload));
    gate.open();
    answered(&mut app, &signals);
    texts.push(shown(&app.upload_view()));
    texts.push(shown(&app.upload.test));

    assert!(texts[0].contains("Save"), "the request is shown: {}", texts[0]);
    for text in texts {
        assert!(!text.contains(SECRET), "{text}");
    }
}

thread_local! {
    /// What the hook below saw in the page's context.
    static SEEN: std::cell::RefCell<Vec<PasswordState>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn a_page_reads_the_upload_view_and_asks_through_its_context() {
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.page_hook = Some(|cx| {
        // Frames follow the first: ask once.
        if !SEEN.with_borrow(Vec::is_empty) {
            return;
        }
        SEEN.with_borrow_mut(|seen| seen.push(cx.upload.password));
        cx.upload_request = Some(test(UploadSettings::default(), None));
    });
    app.upload.password = None;
    app.upload.password_state = PasswordState::Known(Some(Where::File));

    // The harness draws the first frame as it is built.
    let harness = test_harness(app);

    assert_eq!(SEEN.take(), [PasswordState::Known(Some(Where::File))]);
    // Nothing to test with: the answer is at once.
    assert_eq!(outcome(harness.state().upload_view().test), "Done(NoPassword)");
}

#[test]
fn a_frame_takes_in_the_answer_of_a_test() {
    let gate = Gate::new(true);
    let (test_connection, _calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    let signals = ask(&mut app, test(trusted_settings(), None));
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()));
    let mut harness = test_harness(app);

    harness.run();

    assert_eq!(outcome(harness.state().upload_view().test), "Done(Reached(Writable))");
}

// Leaving the Website tab

/// The app with a finished test (against `writable`) and the Website tab open and drawn.
fn app_with_a_finished_test_on(page: Page) -> egui_kittest::Harness<'static, OH3App> {
    let gate = Gate::new(true);
    let (test_connection, _calls) = tester(writable, &gate);
    let (mut app, _thread) = app(trusted_settings(), Some(OLD));
    app.upload.test_connection = test_connection;
    let signals = ask(&mut app, test(trusted_settings(), None));
    answered(&mut app, &signals);
    app.navigation.go(page);
    let mut harness = test_harness(app);
    harness.run();
    harness
}

#[rstest::rstest]
#[case::another_tab(Page::Configuration(ConfigTab::Display))]
#[case::another_page(Page::Overview)]
fn leaving_the_website_tab_forgets_a_finished_test(#[case] elsewhere: Page) {
    let mut harness = app_with_a_finished_test_on(Page::Configuration(ConfigTab::Website));
    assert_eq!(outcome(harness.state().upload_view().test), "Done(Reached(Writable))");

    harness.state_mut().navigation.go(elsewhere);
    harness.run();

    assert_eq!(outcome(harness.state().upload_view().test), "Idle");
}

#[test]
fn a_test_result_stays_while_the_website_tab_is_shown_and_while_no_form_was_there_to_drop() {
    let mut harness = app_with_a_finished_test_on(Page::Configuration(ConfigTab::Website));
    harness.run();
    assert_eq!(
        outcome(harness.state().upload_view().test),
        "Done(Reached(Writable))",
        "tab shown"
    );

    // A test result of a visit that never drew the tab is not this tab's to forget.
    let mut never_drawn = app_with_a_finished_test_on(Page::Configuration(ConfigTab::Display));
    never_drawn.state_mut().navigation.go(Page::Overview);
    never_drawn.run();

    assert_eq!(
        outcome(never_drawn.state().upload_view().test),
        "Done(Reached(Writable))"
    );
}
