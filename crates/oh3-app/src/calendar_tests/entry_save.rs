//! The entry sheet in the app: it stays open until the worker has answered the save, and a failed save shows in the
//! sheet, not in the page's banner.

use super::app::app;
use super::*;
use crate::app::OH3App;
use crate::test_support::click;
use oh3_ui::store::{Failure, FailureKind, FakeWorker, SaveId, StoreCommand, StoreEvent};
use std::time::Duration;

const FAILED: &str = "Der Kalendereintrag konnte nicht gespeichert werden.";
const BANNER: &str = "Die Änderung konnte nicht gespeichert werden.";

/// The app with a new entry's sheet open and Save pressed: the command is with the worker, unanswered.
fn saving() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Eintrag");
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
    harness.get_by_role_and_label(Role::Label, "Neuer Kalendereintrag");

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(oh3_ui::test_support::saved_entry())));
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
            .is_none()
    );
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
    click(&mut harness, "Neuer Eintrag");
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
    click(&mut harness, "Neuer Eintrag");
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

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(oh3_ui::test_support::saved_entry())));
    drop(worker);
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
            .is_none()
    );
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

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(oh3_ui::test_support::saved_entry())));
    harness.run();

    assert_eq!(
        repaint_delay(&harness),
        Duration::from_secs(60),
        "the minute repaint is left"
    );
}

/// Types `text` into the field with the keyboard focus.
fn type_text(harness: &mut Harness<'static, OH3App>, text: &str) {
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run_steps(8);
}

/// The app with a new entry's sheet and above it the sheet of the new customer "Clara Neu", whose save is sent.
fn adding_a_customer() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    for label in ["Neuer Eintrag", "Kunde, Kein Kunde"] {
        harness.get_by_role_and_label(Role::Button, label).click();
        harness.run_steps(8);
    }
    type_text(&mut harness, "Clara Neu");
    let add = "„Clara Neu“ als neuen Kunden anlegen …";
    harness.get_by_role_and_label(Role::Button, add).click();
    harness.run_steps(8);
    worker.commands();
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    let commands = worker.commands();
    assert!(
        matches!(&commands[..], [StoreCommand::SaveCustomer { save: SaveId(1), customer, .. }] if customer.name() == "Clara Neu"),
        "setup: {commands:?}"
    );
    (harness, worker)
}

#[rstest::rstest]
#[case::in_one_frame(true)]
#[case::the_list_never(false)]
fn a_customer_added_from_the_entry_sheet_is_saved_with_the_entry(#[case] list: bool) {
    let (mut harness, worker) = adding_a_customer();
    let clara = oh3_ui::test_support::customer_id(2);

    worker.emit(StoreEvent::Saved(
        SaveId(1),
        Ok(oh3_ui::store::SavedId::Customer(clara)),
    ));
    if list {
        worker.emit(StoreEvent::Customers(vec![oh3_ui::test_support::customer(
            2,
            "Clara Neu",
            "",
            "",
        )]));
    }
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Button, "Kunde, Clara Neu");
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run_steps(8);

    let commands = worker.commands();
    let links: Vec<_> = commands
        .iter()
        .filter_map(|command| match command {
            StoreCommand::SaveEntry { entry, .. } => Some(entry.link),
            _ => None,
        })
        .collect();
    assert_eq!(links, [oh3_core::EntryLink::Standalone(Some(clara))]);
}

#[test]
fn a_worker_that_ends_while_a_customer_is_added_leaves_both_sheets_usable() {
    let (mut harness, worker) = adding_a_customer();

    drop(worker);
    harness.run_steps(8);

    harness.get_by_label("Der Kunde konnte nicht gespeichert werden.");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Label, "Neuer Kalendereintrag");
    assert!(
        harness.query_by_label(FAILED).is_none(),
        "the entry was not being saved"
    );
}
