//! The restore from the app's side: the file pick asks to confirm, the confirmation hands the store over, and each answer
//! of the backup thread (ADR 0024, Restore). The thread is the fake of `oh3-ui`; its own steps are tested there.

use super::backup_status::LastBackup;
use super::*;
use crate::test_support::{click, sidebar_buttons, test_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::date;
use oh3_core::{Language, Page};
use oh3_storage::{BackupKind, BackupName};
use oh3_ui::backup::{BackupEvent, FakeBackupThread, RestoreOutcome};
use oh3_ui::store::{FailureKind, FakeWorker, StoreEvent};
use rstest::rstest;
use std::path::PathBuf;

const FILE: &str = "/backups/old.sqlite3";

fn backup_name(kind: BackupKind) -> BackupName {
    let time = date(2026, 12, 18).at(18, 5, 0, 0).in_tz("Europe/Berlin").unwrap();
    BackupName::new(&time, kind)
}

fn fixed_clock() -> Timestamp {
    Timestamp::from_second(1_800_000_000).unwrap()
}

/// A German app on a fake store and a fake backup thread, on the Overview.
fn app() -> (Harness<'static, OH3App>, FakeWorker, FakeBackupThread) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app =
        OH3App::with_backups(store, backups).with_settings(crate::test_support::week_settings(), Language::English);
    app.clock = fixed_clock;
    app.calendars = calendar_wiring::Calendars::new(app.settings, fixed_clock);
    let mut harness = test_harness(app);
    harness.run();
    worker.commands();
    (harness, worker, thread)
}

/// Asks to restore `file` and answers the dialog with its "Wiederherstellen" button.
fn confirm(harness: &mut Harness<'static, OH3App>, file: &str) {
    harness
        .state_mut()
        .dialogs
        .open_restore(PathBuf::from(file), "Datei: x".to_owned());
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Wiederherstellen").click();
    harness.run();
}

fn is_restoring(harness: &Harness<'static, OH3App>) -> bool {
    matches!(harness.state().state, State::Restoring)
}

fn done(store: Store) -> BackupEvent {
    BackupEvent::Restored(RestoreOutcome::Done {
        store,
        restored: "old.sqlite3".to_owned(),
        pre_restore: backup_name(BackupKind::PreRestore),
    })
}

#[test]
fn confirming_hands_the_store_to_the_backup_thread_and_the_app_waits() {
    let (mut harness, worker, thread) = app();

    confirm(&mut harness, FILE);

    let (file, store) = thread.take_restore().expect("the store was handed over");
    assert_eq!(file, PathBuf::from(FILE));
    // The very store the app had: what the old worker is told reaches the store handed over.
    worker.emit(StoreEvent::Studios(Vec::new()));
    assert!(store.try_events().len() == 1, "not the app's store");
    assert!(is_restoring(&harness));
    assert!(harness.state().backup_status.restoring);
    assert!(!harness.state().dialogs.is_open(), "the dialog stays open");
}

#[test]
fn while_restoring_the_layer_shows_and_neither_sidebar_nor_commands_work() {
    let (mut harness, _worker, _thread) = app();
    assert!(
        !sidebar_buttons(&harness, "Kunden").is_empty(),
        "setup: the sidebar is there"
    );

    confirm(&mut harness, FILE);

    harness.get_by_label("Daten werden wiederhergestellt …");
    assert!(sidebar_buttons(&harness, "Kunden").is_empty(), "the sidebar is drawn");
    assert!(harness.query_by_role(Role::Button).is_none(), "a button in the layer");
    let app = harness.state_mut();
    assert!(!app.send(StoreCommand::Watch(Watch::default())));
    let change = StoreCommand::Add(oh3_ui::test_support::name("Neu"), oh3_core::StudioColor::Blue);
    assert!(!app.send(change));
    assert_eq!(app.last_error, None, "no banner for a command the restore dropped");
}

#[test]
fn a_failure_the_store_reported_but_the_window_has_not_shown_survives_the_handover() {
    let (store, worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app = OH3App::with_backups(store, backups);
    let failure = Failure::new(FailureKind::Save, "disk full");
    worker.emit(StoreEvent::Failed(failure.clone()));

    app.start_restore(PathBuf::from(FILE));

    assert_eq!(app.last_error, Some(failure));
    assert!(thread.take_restore().is_some());
}

#[test]
fn a_store_handed_back_unused_when_the_thread_is_gone_keeps_the_app_ready_with_the_banner() {
    let (mut harness, worker, thread) = app();
    drop(thread);

    confirm(&mut harness, FILE);
    harness.run();

    assert!(matches!(harness.state().state, State::Ready(_)), "not ready");
    let failure = harness.state().last_error.clone().expect("a banner");
    assert_eq!(failure.kind, FailureKind::Restore);
    harness.get_by_label("Wiederherstellen fehlgeschlagen");
    // The same store: it still answers.
    worker.emit(StoreEvent::Studios(vec![oh3_ui::test_support::studio(1, "Alt")]));
    harness.run();
    assert_eq!(harness.state().studios().len(), 1);
}

#[test]
fn a_thread_that_ends_without_an_answer_leaves_the_cut_off_screen() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let taken = thread.take_restore();
    drop(thread);

    harness.run();

    harness.get_by_label("Die Wiederherstellung wurde abgebrochen; bitte die App neu starten.");
    assert!(sidebar_buttons(&harness, "Kunden").is_empty());
    drop(taken);
}

#[test]
fn a_thread_that_ends_while_the_app_is_ready_changes_no_screen() {
    let (mut harness, _worker, thread) = app();

    drop(thread);
    harness.run();

    assert!(matches!(harness.state().state, State::Ready(_)));
}

#[test]
fn an_answer_is_taken_in_even_when_the_thread_ended_right_after_it() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, _new_worker) = Store::fake();
    thread.emit(done(new_store));
    drop(thread);

    harness.run();

    assert!(
        matches!(harness.state().state, State::Ready(_)),
        "cut off after an answer"
    );
}

#[test]
fn lost_leaves_the_screen_that_names_where_the_old_data_is() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();

    thread.emit(BackupEvent::Restored(RestoreOutcome::Lost {
        detail: "disk I/O error".to_owned(),
        old_data: PathBuf::from("/data/backups/pre-restore.sqlite3"),
    }));
    harness.run();

    harness.get_by_label_contains(
        "konnten nicht wieder geöffnet werden. Sie liegen hier: /data/backups/pre-restore.sqlite3.",
    );
    harness.get_by_label("disk I/O error");
    assert!(sidebar_buttons(&harness, "Kunden").is_empty());
    assert!(!harness.state().backup_status.restoring);
}

/// The Customers page open, so that a page kept is told from the Overview a fresh start opens.
fn on_customers() -> (Harness<'static, OH3App>, FakeWorker, FakeBackupThread) {
    let (mut harness, worker, thread) = app();
    click(&mut harness, "Kunden");
    assert_eq!(harness.state().navigation().page(), Page::Customers, "setup");
    (harness, worker, thread)
}

#[rstest]
#[case::refused(RestoreOutcome::Refused { store: Store::fake().0, detail: "not a backup".to_owned() }, "not a backup")]
#[case::failed(RestoreOutcome::Failed { store: Store::fake().0, detail: "rename failed".to_owned(), put_back: false }, "rename failed")]
#[case::put_back(
    RestoreOutcome::Failed { store: Store::fake().0, detail: "rename failed".to_owned(), put_back: true },
    "rename failed Die bisherigen Daten wurden wiederhergestellt."
)]
fn a_refused_or_failed_restore_keeps_the_page_and_the_banner_says_why(
    #[case] outcome: RestoreOutcome,
    #[case] text: &str,
) {
    let (mut harness, _worker, thread) = on_customers();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();

    thread.emit(BackupEvent::Restored(outcome));
    harness.run();

    assert!(matches!(harness.state().state, State::Ready(_)));
    assert_eq!(harness.state().navigation().page(), Page::Customers);
    harness.get_by_label("Wiederherstellen fehlgeschlagen");
    harness.get_by_label(text);
    assert!(!harness.state().backup_status.restoring);
    assert!(!sidebar_buttons(&harness, "Kunden").is_empty(), "the window is back");
}

#[test]
fn the_english_put_back_sentence_follows_the_detail() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    rust_i18n::set_locale("en");

    thread.emit(BackupEvent::Restored(RestoreOutcome::Failed {
        store: Store::fake().0,
        detail: "rename failed".to_owned(),
        put_back: true,
    }));
    harness.run();

    harness.get_by_label("rename failed The previous data was put back.");
    harness.get_by_label("Restore failed");
}

#[test]
fn a_save_still_waiting_when_the_restore_is_refused_fails_instead_of_waiting_for_good() {
    let (mut harness, _worker, thread) = app();
    let waiting = harness.state_mut().dialogs_mut().open_waiting_customer(0.0);
    harness.run();
    harness.state_mut().start_restore(PathBuf::from(FILE));
    let _taken = thread.take_restore();
    assert_eq!(
        harness.state_mut().dialogs_mut().pending_saves().collect::<Vec<_>>(),
        [waiting],
        "setup: the sheet waits for the old store"
    );

    // The new store's worker lives on: only the answer to the old store's save is missing.
    let (new_store, _new_worker) = Store::fake();
    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: new_store,
        detail: "x".to_owned(),
    }));
    harness.run();

    assert_eq!(harness.state_mut().dialogs_mut().pending_saves().next(), None);
    let failure = harness.state_mut().dialogs_mut().customer_sheet_failure().cloned();
    assert_eq!(failure, Some(store_events::gone()));
}

#[test]
fn a_quick_save_still_waiting_when_the_restore_is_refused_gives_its_value_back() {
    use oh3_core::{Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, CustomerId};
    let id = BookingId(uuid::Uuid::from_u128(1));
    let (mut harness, worker, thread) = app();
    worker.emit(StoreEvent::Bookings(vec![BookingSummary {
        booking: Booking {
            id,
            customer: CustomerId(uuid::Uuid::from_u128(1)),
            day: date(2026, 3, 30),
            status: BookingStatus::Confirmed,
            paid: false,
            details: BookingInfo::default(),
        },
        entries: Vec::new(),
    }]));
    harness.run();
    let status = |harness: &Harness<'static, OH3App>| harness.state().directory.booking(id).unwrap().booking.status;
    harness
        .state_mut()
        .change_booking(crate::pages::BookingChange::Status(id, BookingStatus::Cancelled));
    assert_eq!(
        status(&harness),
        BookingStatus::Cancelled,
        "setup: the pick shows at once"
    );
    harness.state_mut().start_restore(PathBuf::from(FILE));
    let _taken = thread.take_restore();

    let (new_store, _new_worker) = Store::fake();
    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: new_store,
        detail: "x".to_owned(),
    }));
    harness.run();

    assert_eq!(status(&harness), BookingStatus::Confirmed);
    assert!(harness.state().quick_saves.is_empty());
}

#[test]
fn after_a_refusal_the_new_store_hears_the_watch_and_is_the_one_the_app_uses() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, new_worker) = Store::fake();
    let watch = harness.state().watch;
    assert!(watch.calendar.is_some(), "setup: the Overview watches a range");

    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: new_store,
        detail: "x".to_owned(),
    }));
    harness.run();

    assert_eq!(new_worker.commands(), [StoreCommand::Watch(watch)]);
    new_worker.emit(StoreEvent::Studios(vec![oh3_ui::test_support::studio(1, "Alt")]));
    harness.run();
    assert_eq!(harness.state().studios().len(), 1);
}

/// An app with data of every list, a sheet, a banner and the Customers page open, and a restore that is done; also the
/// fake thread (the harness has the store it was handed) and the old and the new store's workers.
fn answered_with_done() -> (Harness<'static, OH3App>, FakeWorker, FakeWorker, FakeBackupThread) {
    let (mut harness, worker, thread) = on_customers();
    worker.emit(StoreEvent::Studios(vec![oh3_ui::test_support::studio(1, "Neu")]));
    worker.emit(StoreEvent::Customers(vec![oh3_ui::test_support::customer(
        1, "Anna", "", "",
    )]));
    harness.run();
    assert_eq!(harness.state().studios().len(), 1, "setup");
    harness.state_mut().last_error = Some(Failure::new(FailureKind::Save, "old"));
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    harness.state_mut().dialogs.open_new_customer();
    let (new_store, new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();
    (harness, worker, new_worker, thread)
}

#[test]
fn a_finished_restore_starts_the_app_again_on_the_new_store_at_the_overview() {
    let (harness, _old, new_worker, _thread) = answered_with_done();

    let app = harness.state();
    assert!(matches!(app.state, State::Ready(_)));
    assert_eq!(app.navigation().page(), Page::Overview);
    assert!(app.studios().is_empty(), "the old lists");
    assert_eq!(app.directory.customers().len(), 0, "the old customers");
    assert!(!app.dialogs.is_open(), "a dialog stays");
    assert_eq!(app.last_error, None);
    assert!(
        new_worker
            .commands()
            .iter()
            .any(|command| matches!(command, StoreCommand::Watch(watch) if watch.calendar.is_some())),
        "the new store was not asked for the calendar's entries"
    );
}

#[test]
fn a_finished_restore_shows_what_was_restored_and_keeps_the_settings_and_the_backup_state() {
    let (mut harness, _worker, thread) = app();
    let settings = harness.state().settings();
    harness.state_mut().backup_settings.interval = oh3_core::BackupInterval::Hours4;
    harness.state_mut().backup_status.failing = true;
    harness.state_mut().backup_tab = crate::pages::backup::BackupTabState::new(
        PathBuf::from("/data"),
        std::sync::Arc::new(|_| None),
        std::sync::Arc::new(|_| {}),
    );
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, _new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();

    let app = harness.state();
    assert_eq!(
        app.backup_status.last,
        Some(LastBackup::Restored("old.sqlite3".to_owned()))
    );
    assert!(!app.backup_status.restoring);
    assert_eq!(app.settings(), settings);
    assert_eq!(app.backup_settings.interval, oh3_core::BackupInterval::Hours4);
    assert!(app.backups.is_some(), "the backup thread's handle");
    assert!(app.backup_status.failing, "the status of the thread");
    assert_eq!(
        app.backup_tab.default_folder(),
        PathBuf::from("/data").join(oh3_storage::BACKUP_DIR_NAME),
        "the tab"
    );
    assert_eq!((app.clock)(), fixed_clock());
    assert_eq!(app.os_language, Language::English);
    // Still the thread of before: it hears the next command.
    harness.state_mut().backup_now();
    assert_eq!(thread.commands(), [oh3_ui::backup::BackupCommand::Now]);
}

#[test]
fn finishing_the_backups_while_restoring_takes_the_handle_for_the_exit() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    assert!(is_restoring(&harness));

    harness.state_mut().finish_backups();

    assert!(harness.state().backups.is_none(), "the handle was not used up");
}

#[rstest]
#[case::one_of_ours(
    "/b/oh3-backup_2026-12-18_18-05-00+0100_manual.sqlite3",
    "Sicherung vom Fr., 18.12.2026, 18:05 (manuell)"
)]
#[case::another_file("/home/studio/Desktop/mein.sqlite3", "Datei: mein.sqlite3")]
fn a_picked_file_asks_for_confirmation_naming_the_backup_or_the_file(#[case] file: &str, #[case] line: &str) {
    rust_i18n::set_locale("de");
    let (store, _worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app = OH3App::with_backups(store, backups);
    app.backup_tab = crate::pages::backup::BackupTabState::inert().with_restore_pick(PathBuf::from(file));

    let mut harness = test_harness(app);
    harness.run();

    harness.get_by_label("Daten wiederherstellen?");
    harness.get_by_label(line);
    assert!(thread.take_restore().is_none(), "restored before it was confirmed");
}

fn repaint_delay(harness: &Harness<'static, OH3App>) -> std::time::Duration {
    harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

#[test]
fn the_layer_looks_again_at_least_every_poll_interval_to_notice_a_thread_that_ended() {
    let (mut harness, _worker, _thread) = app();

    confirm(&mut harness, FILE);

    assert!(repaint_delay(&harness) <= ANSWER_POLL, "{:?}", repaint_delay(&harness));
}

#[test]
fn a_picked_file_wakes_the_window_to_draw_the_dialog() {
    let (mut harness, _worker, _thread) = app();
    harness.run_steps(5);
    harness.state_mut().backup_tab =
        crate::pages::backup::BackupTabState::inert().with_restore_pick(PathBuf::from(FILE));

    harness.step();

    assert_eq!(repaint_delay(&harness), std::time::Duration::ZERO);
}

#[test]
fn a_thread_gone_between_the_frames_start_leaves_the_restore_failure_in_the_banner() {
    let (store, _worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app = OH3App::with_backups(store, backups);
    app.clock = fixed_clock;
    drop(thread);

    app.start_restore(PathBuf::from(FILE));
    app.apply_backup_events();

    assert_eq!(
        app.last_error.as_ref().map(|failure| failure.kind),
        Some(FailureKind::Restore)
    );
    // The status knows the thread is gone too: it shows the failure and no backup is thought to run.
    assert_eq!(app.backup_status.running, None);
    assert_eq!(
        app.backup_status.last,
        Some(LastBackup::Failed {
            kind: None,
            detail: super::backup_status::GONE_DETAIL.to_owned(),
            at: fixed_clock()
        })
    );
}

#[test]
fn a_restore_asked_for_without_a_ready_store_hands_nothing_over() {
    let (store, _worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app = OH3App::with_backups(store, backups);
    app.state = State::Failed(StartupError::RestoreCutOff);

    app.start_restore(PathBuf::from(FILE));

    assert!(matches!(app.state, State::Failed(StartupError::RestoreCutOff)));
    assert!(thread.take_restore().is_none());
    assert!(!app.backup_status.restoring);
}

#[test]
fn a_restore_without_a_backup_thread_keeps_the_store_and_says_so() {
    let (store, _worker) = Store::fake();
    let mut app = OH3App::with_store(store);

    app.start_restore(PathBuf::from(FILE));

    assert!(matches!(app.state, State::Ready(_)));
    assert_eq!(
        app.last_error.as_ref().map(|failure| failure.kind),
        Some(FailureKind::Restore)
    );
}

#[rstest]
#[case::lost(
    false,
    "The restore failed, and the previous data could not be opened again. It is here: /data/old.sqlite3. Please restart the app."
)]
#[case::cut_off(true, "The restore was cut off; please restart the app.")]
fn the_screens_that_end_a_restore_speak_english(#[case] thread_ends: bool, #[case] text: &str) {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    rust_i18n::set_locale("en");

    if thread_ends {
        drop(thread);
    } else {
        thread.emit(BackupEvent::Restored(RestoreOutcome::Lost {
            detail: "disk I/O error".to_owned(),
            old_data: PathBuf::from("/data/old.sqlite3"),
        }));
    }
    harness.run();

    harness.get_by_label("Restore failed");
    harness.get_by_label(text);
}

#[test]
fn the_calendars_mode_changed_in_this_session_is_still_saved_after_a_restore() {
    let (mut harness, _worker, thread) = app();
    click(&mut harness, "Monat");
    assert_eq!(
        harness.state().settings_to_save().overview.mode,
        oh3_core::CalendarMode::Month,
        "setup"
    );
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, _new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();

    assert_eq!(
        harness.state().settings_to_save().overview.mode,
        oh3_core::CalendarMode::Month
    );
}

#[test]
fn a_picked_file_waits_for_the_sheet_that_is_open_and_asks_when_it_is_closed() {
    let (mut harness, _worker, _thread) = app();
    harness.state_mut().dialogs.open_new_customer();
    harness.run();
    harness.state_mut().backup_tab =
        crate::pages::backup::BackupTabState::inert().with_restore_pick(PathBuf::from(FILE));

    harness.run_steps(3);
    assert!(
        harness.query_by_label("Daten wiederherstellen?").is_none(),
        "above the sheet"
    );

    egui_kittest::kittest::Queryable::get_by_role_and_label(&harness, Role::Button, "Abbrechen").click();
    harness.run_steps(3);

    harness.get_by_label("Daten wiederherstellen?");
}
