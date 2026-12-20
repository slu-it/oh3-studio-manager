//! The app and the website thread: the status the events make, the banner rule and what the app sends on (ADR 0026).

use super::website_status::{GONE_DETAIL, LastUpload, LastWebsite, WebsiteStatus, banner_for};
use super::*;
use crate::test_support::test_harness;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use jiff::civil::{Date, date};
use oh3_core::{ConfigTab, Page};
use oh3_ui::store::{Failure, FailureKind, StoreCommand, StoreEvent};
use oh3_ui::website::{FakeWebsiteThread, Website, WebsiteCommand, WebsiteEvent};
use oh3_upload::UploadError;
use rstest::rstest;

fn berlin(minute: i8) -> jiff::ZonedDateTime {
    date(2026, 12, 20).at(14, minute, 0, 0).in_tz("Europe/Berlin").unwrap()
}

fn done(minute: i8) -> WebsiteEvent {
    WebsiteEvent::Done {
        at: berlin(minute),
        written: oh3_website::Written {
            studios: 1,
            changed: 2,
            removed: 0,
        },
    }
}

fn failed(manual: bool) -> WebsiteEvent {
    WebsiteEvent::Failed {
        detail: "disk full".to_owned(),
        manual,
    }
}

fn disk_full() -> Failure {
    Failure::new(FailureKind::Website, "disk full")
}

#[rstest]
#[case::the_first_failure(false, false, Some(disk_full()))]
#[case::the_second_failure_of_a_run(true, false, None)]
#[case::a_manual_failure_in_a_run(true, true, Some(disk_full()))]
#[case::a_first_manual_failure(false, true, Some(disk_full()))]
fn the_banner_shows_the_first_failure_of_a_run_and_every_manual_one(
    #[case] failing: bool,
    #[case] manual: bool,
    #[case] expected: Option<Failure>,
) {
    assert_eq!(banner_for(FailureKind::Website, failing, manual, "disk full"), expected);
}

#[test]
fn done_is_the_last_result_and_ends_the_failures() {
    let mut status = WebsiteStatus::default();
    status.apply(failed(false));

    let banner = status.apply(done(3));

    assert_eq!(banner, None);
    assert_eq!(status.last, Some(LastWebsite::Done(berlin(3))));
    assert!(!status.failing);
}

#[test]
fn a_failure_is_kept_with_its_text_and_starts_a_run() {
    let mut status = WebsiteStatus::default();
    status.apply(done(1));

    let banner = status.apply(failed(false));

    assert_eq!(banner, Some(disk_full()));
    assert_eq!(status.last, Some(LastWebsite::Failed("disk full".to_owned())));
    assert!(status.failing);
}

#[test]
fn only_the_first_failure_of_a_run_reaches_the_banner_and_a_done_between_resets() {
    let mut status = WebsiteStatus::default();

    assert_eq!(status.apply(failed(false)), Some(disk_full()), "first");
    assert_eq!(status.apply(failed(false)), None, "second");
    assert_eq!(status.apply(failed(true)), Some(disk_full()), "manual in the run");
    status.apply(done(1));
    assert_eq!(status.apply(failed(false)), Some(disk_full()), "first after the done");
}

#[test]
fn a_due_changes_nothing() {
    let mut status = WebsiteStatus::default();
    status.apply(done(1));
    let before = format!("{status:?}");

    let banner = status.apply(WebsiteEvent::Due(date(2026, 12, 20)));

    assert_eq!((banner, format!("{status:?}")), (None, before));
}

#[test]
fn the_gone_thread_is_a_failure_reported_once() {
    let mut status = WebsiteStatus::default();

    let first = status.thread_gone(false);
    let second = status.thread_gone(false);

    assert_eq!(first, Some(Failure::new(FailureKind::Website, GONE_DETAIL)));
    assert_eq!(second, None);
    assert_eq!(status.last, Some(LastWebsite::Failed(GONE_DETAIL.to_owned())));
    assert!(status.failing);
}

#[test]
fn a_status_told_of_a_gone_thread_after_a_failure_keeps_that_failure() {
    let mut status = WebsiteStatus::default();
    status.apply(failed(false));

    let gone = status.thread_gone(true);

    assert_eq!(gone, None);
    assert_eq!(status.last, Some(LastWebsite::Failed("disk full".to_owned())));
}

fn uploaded(minute: i8) -> WebsiteEvent {
    WebsiteEvent::Uploaded {
        at: berlin(minute),
        uploaded: 6,
        removed: 1,
        manual: false,
    }
}

fn upload_failed(manual: bool) -> WebsiteEvent {
    WebsiteEvent::UploadFailed {
        at: berlin(1),
        error: UploadError::Timeout,
        manual,
    }
}

fn timed_out() -> Failure {
    Failure::new(FailureKind::WebsiteUpload, UploadError::Timeout)
}

#[test]
fn the_banner_of_an_upload_is_its_own_kind() {
    assert_eq!(
        banner_for(FailureKind::WebsiteUpload, false, false, "timed out"),
        Some(timed_out())
    );
}

#[test]
fn an_upload_is_the_upload_status_ends_its_failures_and_leaves_the_files_status() {
    let mut status = WebsiteStatus::default();
    status.apply(failed(false));
    status.apply(upload_failed(false));

    let banner = status.apply(uploaded(3));

    assert_eq!(banner, None);
    assert_eq!(
        status.upload,
        Some(LastUpload::Done {
            at: berlin(3),
            uploaded: 6,
            removed: 1
        })
    );
    assert!(!status.upload_failing);
    assert_eq!(status.last, Some(LastWebsite::Failed("disk full".to_owned())));
    assert!(status.failing);
}

#[test]
fn a_failed_upload_is_kept_with_its_error_starts_a_run_and_leaves_the_files_status() {
    let mut status = WebsiteStatus::default();
    status.apply(done(1));

    let banner = status.apply(upload_failed(false));

    assert_eq!(banner, Some(timed_out()));
    assert_eq!(status.upload, Some(LastUpload::Failed(UploadError::Timeout)));
    assert!(status.upload_failing);
    assert_eq!(status.last, Some(LastWebsite::Done(berlin(1))));
    assert!(!status.failing);
}

#[test]
fn only_the_first_upload_failure_of_a_run_and_every_manual_one_reach_the_banner() {
    let mut status = WebsiteStatus::default();
    status.apply(failed(false));

    assert_eq!(
        status.apply(upload_failed(false)),
        Some(timed_out()),
        "first, in a run of the files' failures"
    );
    assert_eq!(status.apply(upload_failed(false)), None, "second");
    assert_eq!(
        status.apply(upload_failed(true)),
        Some(timed_out()),
        "manual in the run"
    );
    status.apply(uploaded(2));
    assert_eq!(
        status.apply(upload_failed(false)),
        Some(timed_out()),
        "first after the upload"
    );
}

#[test]
fn a_changed_key_keeps_both_keys_for_the_prompt() {
    let key = |line: &str| Box::new(oh3_upload::HostKey::parse(line).unwrap());
    let trusted = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";
    let offered = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDF2ZaPcU0lsTd3PLp875lgvA+wb6n2Geid0BPwEp0Vp";
    let mut status = WebsiteStatus::default();

    status.apply(WebsiteEvent::UploadFailed {
        at: berlin(1),
        error: UploadError::KeyChanged {
            trusted: key(trusted),
            offered: key(offered),
        },
        manual: false,
    });

    let Some(LastUpload::Failed(UploadError::KeyChanged {
        trusted: kept,
        offered: new,
    })) = &status.upload
    else {
        panic!("{:?}", status.upload);
    };
    assert_eq!(
        (kept.to_line(), new.to_line()),
        (trusted.to_owned(), offered.to_owned())
    );
}

#[test]
fn uploads_off_end_a_run_of_upload_failures() {
    let mut status = WebsiteStatus::default();
    status.apply(upload_failed(false));

    status.upload_off();

    assert_eq!(status.upload, Some(LastUpload::Off));
    assert!(!status.upload_failing);
    assert_eq!(status.apply(upload_failed(false)), Some(timed_out()));
}

#[test]
fn an_unreadable_password_is_the_upload_status() {
    let mut status = WebsiteStatus::default();
    let error = || oh3_upload::secret::SecretError::Keychain {
        detail: "prompt dismissed".to_owned(),
    };

    status.password_unreadable(error());

    assert_eq!(status.upload, Some(LastUpload::PasswordUnreadable(error())));
}

fn app() -> (OH3App, FakeWebsiteThread, oh3_ui::store::FakeWorker) {
    let (store, worker) = Store::fake();
    let (website, thread) = Website::fake();
    (OH3App::with_website(store, website), thread, worker)
}

/// The reads of the public calendars the app asked its store for.
fn asked(worker: &oh3_ui::store::FakeWorker) -> Vec<Date> {
    worker
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            StoreCommand::PublicCalendar { today } => Some(today),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case::studios(StoreEvent::Studios(Vec::new()), 1)]
#[case::entry_types(StoreEvent::EntryTypes(Vec::new()), 1)]
#[case::bookings(StoreEvent::Bookings(Vec::new()), 1)]
#[case::planning(StoreEvent::Planning(Planning::default()), 1)]
// A list that could not be read after a write arrives as a failure in its place (ADR 0026).
#[case::failed(StoreEvent::Failed(Failure::new(FailureKind::Load, "no list")), 1)]
#[case::customers(StoreEvent::Customers(Vec::new()), 0)]
#[case::entries(StoreEvent::Entries(Watch::default(), Vec::new()), 0)]
#[case::entry_count(StoreEvent::EntryCount(CountOf::Studio(oh3_ui::test_support::id(1)), 3), 0)]
fn a_list_of_the_calendar_data_or_a_failure_counts_as_one_change_and_the_others_do_not(
    #[case] event: StoreEvent,
    #[case] changes: usize,
) {
    let (mut app, thread, worker) = app();

    worker.emit(event);
    app.apply_store_events();

    assert_eq!(thread.commands(), vec![WebsiteCommand::Changed; changes]);
}

#[test]
fn a_due_asks_the_store_once() {
    let (app, thread, worker) = app();
    let mut harness = test_harness(app);
    thread.emit(WebsiteEvent::Due(date(2026, 12, 20)));

    harness.run();
    harness.run();

    assert_eq!(asked(&worker), vec![date(2026, 12, 20)]);
}

#[test]
fn a_due_during_a_restore_waits_for_the_store_and_is_then_sent_once() {
    let (mut app, thread, _worker) = app();
    let (store, new_worker) = Store::fake();
    app.state = State::Restoring;
    thread.emit(WebsiteEvent::Due(date(2026, 12, 20)));

    app.apply_website_events();
    app.apply_website_events();
    assert_eq!(app.website.due, Some(date(2026, 12, 20)), "kept while restoring");
    app.state = State::Ready(store);
    app.apply_website_events();
    app.apply_website_events();

    assert_eq!(app.website.due, None, "sent");
    assert_eq!(asked(&new_worker), vec![date(2026, 12, 20)]);
}

#[test]
fn the_answer_of_the_store_goes_to_the_website_thread() {
    let (mut app, thread, worker) = app();
    let data = oh3_ui::store::PublicCalendarData {
        first: date(2026, 12, 20),
        last: date(2027, 3, 20),
        studios: Vec::new(),
        types: Vec::new(),
        entries: Vec::new(),
        statuses: std::collections::HashMap::new(),
        planning: Planning::default(),
    };

    worker.emit(StoreEvent::PublicCalendar(Ok(data.clone())));
    worker.emit(StoreEvent::PublicCalendar(Err(disk_full())));
    app.apply_store_events();

    assert_eq!(
        thread.commands(),
        vec![
            WebsiteCommand::Answer(Ok(data)),
            WebsiteCommand::Answer(Err(disk_full()))
        ]
    );
}

#[test]
fn the_events_of_the_thread_make_the_status_the_next_frame_shows() {
    let (app, thread, _worker) = app();
    let mut harness = test_harness(app);
    thread.emit(done(3));

    harness.run();

    assert_eq!(harness.state().website.status.last, Some(LastWebsite::Done(berlin(3))));
}

#[test]
fn the_first_failure_of_a_run_shows_in_the_banner_and_the_second_does_not() {
    let (app, thread, _worker) = app();
    let mut harness = test_harness(app);

    thread.emit(failed(false));
    harness.run();
    assert_eq!(harness.state().last_error, Some(disk_full()));
    harness.state_mut().last_error = None;
    thread.emit(failed(false));
    harness.run();

    assert_eq!(harness.state().last_error, None);
}

#[test]
fn a_failed_manual_run_shows_in_the_banner_inside_a_run_of_failures() {
    let (app, thread, _worker) = app();
    let mut harness = test_harness(app);
    thread.emit(failed(false));
    harness.run();
    harness.state_mut().last_error = None;

    thread.emit(failed(true));
    harness.run();

    assert_eq!(harness.state().last_error, Some(disk_full()));
}

#[test]
fn a_thread_that_runs_leaves_the_status_and_the_banner_empty() {
    let (app, _thread, _worker) = app();
    let harness = test_harness(app);

    assert_eq!(harness.state().website.status, WebsiteStatus::default());
    assert_eq!(harness.state().last_error, None);
}

// A thread that could not be spawned says why and is gone in the same frame.
#[test]
fn a_thread_gone_after_saying_why_keeps_its_own_failure() {
    let (app, thread, _worker) = app();
    thread.emit(failed(false));
    drop(thread);
    let mut harness = test_harness(app);

    harness.run();

    assert_eq!(harness.state().last_error, Some(disk_full()));
    harness.state_mut().last_error = None;
    harness.run();
    assert_eq!(
        harness.state().last_error,
        None,
        "the end of the thread is not reported on top of it"
    );
}

#[test]
fn a_failure_without_a_banner_does_not_explain_a_thread_gone_in_the_same_frame() {
    let (app, thread, _worker) = app();
    let mut harness = test_harness(app);
    thread.emit(failed(false));
    harness.run();
    harness.state_mut().last_error = None;

    thread.emit(failed(false));
    drop(thread);
    harness.run();

    assert_eq!(
        harness.state().last_error,
        Some(Failure::new(FailureKind::Website, GONE_DETAIL))
    );
    assert_eq!(
        harness.state().website.status.last,
        Some(LastWebsite::Failed(GONE_DETAIL.to_owned()))
    );
}

#[test]
fn a_gone_thread_fails_the_status_and_shows_the_banner_once() {
    let (app, thread, _worker) = app();
    let mut harness = test_harness(app);
    drop(thread);

    harness.run();
    let shown = harness.state().last_error.clone();
    harness.state_mut().last_error = None;
    harness.run();

    assert_eq!(shown, Some(Failure::new(FailureKind::Website, GONE_DETAIL)));
    assert_eq!(harness.state().last_error, None, "not again");
    assert_eq!(
        harness.state().website.status.last,
        Some(LastWebsite::Failed(GONE_DETAIL.to_owned()))
    );
}

#[test]
fn generate_now_on_the_tab_reaches_the_website_thread_once() {
    rust_i18n::set_locale("de");
    let (mut app, thread, _worker) = app();
    app.navigation.go(Page::Configuration(ConfigTab::Website));
    let mut harness = test_harness(app);
    harness.run();

    harness.get_by_role_and_label(Role::Button, "Jetzt erzeugen").click();
    harness.run();
    harness.run();

    assert_eq!(thread.commands(), vec![WebsiteCommand::Now]);
}

#[test]
fn a_restore_keeps_the_website_status_and_the_thread() {
    let (mut app, thread, _worker) = app();
    app.website.status.last = Some(LastWebsite::Done(berlin(3)));
    app.website.due = Some(date(2026, 12, 20));
    let (store, _new_worker) = Store::fake();

    app.start_again(store);

    assert_eq!(app.website.status.last, Some(LastWebsite::Done(berlin(3))));
    assert_eq!(app.website.due, Some(date(2026, 12, 20)));
    app.website.thread.as_ref().unwrap().changed();
    assert_eq!(thread.commands(), vec![WebsiteCommand::Changed]);
}
