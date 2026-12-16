//! The entry sheet in the app: it stays open until the worker has answered the save, and a failed save shows in the
//! sheet, not in the page's banner.

use super::app::app;
use super::*;
use crate::app::OH3App;
use crate::store::{Failure, FailureKind, FakeWorker, SaveId, StoreCommand, StoreEvent};
use crate::test_support::click;
use std::time::Duration;

const FAILED: &str = "Der Termin konnte nicht gespeichert werden.";
const BANNER: &str = "Die Änderung konnte nicht gespeichert werden.";

/// The app with a new entry's sheet open and Save pressed: the command is with the worker, unanswered.
fn saving() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Termin");
    click(&mut harness, "Speichern");
    (harness, worker)
}

fn saves(worker: &FakeWorker) -> Vec<SaveId> {
    worker
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            StoreCommand::SaveEntry { save, .. } => Some(save),
            _ => None,
        })
        .collect()
}

fn refused() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

fn repaint_delay(harness: &Harness<'static, OH3App>) -> Duration {
    harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

#[test]
fn the_sheet_stays_open_until_the_worker_confirms_and_then_closes() {
    let (mut harness, worker) = saving();
    assert_eq!(saves(&worker), [SaveId(1)]);
    harness.get_by_role_and_label(Role::Label, "Neuer Termin");

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(crate::test_support::saved_entry())));
    harness.run();

    assert!(harness.query_by_role_and_label(Role::Label, "Neuer Termin").is_none());
}

#[test]
fn a_failed_save_shows_in_the_sheet_and_not_in_the_banner() {
    let (mut harness, worker) = saving();

    worker.emit(StoreEvent::Saved(SaveId(1), Err(refused())));
    harness.run();

    harness.get_by_label(FAILED);
    harness.get_by_label("database is locked");
    assert!(harness.query_by_label(BANNER).is_none(), "the banner shows it as well");
}

#[test]
fn the_lists_that_follow_a_failed_save_do_not_change_what_was_typed() {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Termin");
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    title.focus();
    title.type_text("Shooting");
    harness.run();
    click(&mut harness, "Speichern");

    worker.emit(StoreEvent::Saved(SaveId(1), Err(refused())));
    worker.emit(StoreEvent::Studios(vec![coloured(1, "A", StudioColor::Blue)]));
    worker.emit(StoreEvent::Entries(super::entry_sheet::week_watch(), Vec::new()));
    harness.run();

    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    assert_eq!(title.value().as_deref(), Some("Shooting"));
}

#[test]
fn a_dead_worker_fails_the_save_instead_of_leaving_the_sheet_locked() {
    let (mut harness, worker) = saving();

    drop(worker);
    harness.run();

    harness.get_by_label(FAILED);
    assert!(
        !harness
            .get_by_role_and_label(Role::Button, "Speichern")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_dead_worker_fails_every_pending_save_in_the_same_frame() {
    let (mut harness, worker) = saving();
    let second = harness.state_mut().dialogs_mut().open_waiting_customer(0.0);
    let pending: Vec<SaveId> = harness.state_mut().dialogs_mut().pending_saves().collect();
    assert_eq!(pending, [SaveId(1), second], "setup: two sheets wait");

    drop(worker);
    harness.step();

    let pending: Vec<SaveId> = harness.state_mut().dialogs_mut().pending_saves().collect();
    assert_eq!(pending, [], "still waiting");
    let failure = harness.state_mut().dialogs_mut().customer_sheet_failure().cloned();
    assert_eq!(
        failure,
        Some(Failure::new(FailureKind::Save, "the storage worker is not running"))
    );
    harness.run();
    harness.get_by_label(FAILED);
}

#[test]
fn saving_with_a_worker_that_is_already_gone_fails_at_once() {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Termin");
    drop(worker);

    // The frame of the click: the command that cannot be queued is answered in it, not a frame later.
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.step();
    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_none(),
        "still waiting"
    );

    harness.run();
    harness.get_by_label(FAILED);
}

#[test]
fn a_save_that_is_answered_just_before_the_worker_ends_still_succeeds() {
    let (mut harness, worker) = saving();

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(crate::test_support::saved_entry())));
    drop(worker);
    harness.run();

    assert!(harness.query_by_role_and_label(Role::Label, "Neuer Termin").is_none());
    assert!(harness.query_by_label(FAILED).is_none());
}

#[test]
fn a_pending_save_asks_for_a_repaint_every_second_and_nothing_else_does() {
    let (mut harness, worker) = saving();
    harness.run_steps(4);
    assert_eq!(
        repaint_delay(&harness),
        Duration::from_secs(1),
        "waiting for the answer"
    );

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(crate::test_support::saved_entry())));
    harness.run();

    assert_eq!(
        repaint_delay(&harness),
        Duration::from_secs(60),
        "the minute repaint is left"
    );
}
