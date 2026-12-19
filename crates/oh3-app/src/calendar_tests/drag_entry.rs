//! Dragging an entry in the day and week grid to another time or day, or one of its edges.

use super::app::app;
use super::entry_sheet::{answer, week_watch};
use super::*;
use crate::app::OH3App;
use crate::test_support::content_buttons;
use oh3_core::NewEntry;
use oh3_core::TypePattern;
use oh3_ui::store::{FakeWorker, StoreCommand, StoreEvent, Watch};
use oh3_ui::test_support::entry_id;
use oh3_ui::test_support::{drag, pointer_button, press_and_move};

/// The app in the combined Week with `entries` confirmed and the commands so far drained.
pub(super) fn app_showing(entries: Vec<CalendarEntry>) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    answer(&mut harness, &worker, week_watch(), entries);
    worker.commands();
    (harness, worker)
}

/// The update that gives [`shooting`] another time and changes nothing else.
fn update(time: TimeRange) -> StoreCommand {
    update_of(shooting(), time)
}

/// Whether the one block named `label` is in the column headed `header`.
fn block_in(harness: &Harness<'static, OH3App>, label: &str, header: &str) -> bool {
    let blocks = content_buttons(harness, label);
    let column = rect_of(harness, Role::Label, header);
    blocks.len() == 1 && column.x_range().contains(blocks[0].rect().center().x)
}

#[rstest::rstest]
#[case::later_the_same_day("Mo 14.12.", "14:10", TODAY, "13:30", "15:30")]
#[case::another_day("Do 17.12.", "09:55", date(2026, 12, 17), "09:15", "11:15")]
fn a_moved_entry_is_sent_once_with_only_its_time_changed_and_shown_there_at_once(
    #[case] header: &str,
    #[case] drop: &str,
    #[case] day: Date,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", "10:40"), point(&harness, header, drop));

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), [update(range(day, start, end))]);
    let label = format!("Shooting, {start}–{end}, B, Event");
    assert!(block_in(&harness, &label, header), "{label} not in {header}");
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn an_entry_moves_in_a_studios_column_of_the_combined_day_and_never_to_another_studio() {
    let (mut harness, worker) = app();
    click(&mut harness, "Tag");
    let watch = Watch {
        calendar: Some(super::app::day_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    };
    answer(&mut harness, &worker, watch, vec![shooting()]);
    worker.commands();
    let (from, to) = (point(&harness, "B", "10:40"), point(&harness, "A", "14:10"));

    drag(&mut harness, from, to);

    let commands = worker.commands();
    let [StoreCommand::UpdateEntry(id, new, _)] = &commands[..] else {
        panic!("{commands:?}")
    };
    assert_eq!(
        (*id, new.studio, new.time),
        (entry_id(7), super::id(2), range(TODAY, "13:30", "15:30"))
    );
}

#[test]
fn the_workers_list_replaces_the_moved_entry() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Mo 14.12.", "14:10"),
    );
    drag(&mut harness, from, to);
    assert!(block_in(&harness, "Shooting, 13:30–15:30, B, Event", "Mo 14.12."));

    // As after a failed save: the entry where it was.
    answer(&mut harness, &worker, week_watch(), vec![shooting()]);

    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
}

/// Clicks Save in the open sheet. Its fields scroll in this window, and their scroll bar takes some frames to fade.
fn save(harness: &mut Harness<'static, OH3App>) {
    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.run_steps(8);
}

#[test]
fn a_drop_before_the_worker_sent_the_lists_after_a_save_keeps_what_the_sheet_changed() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    content_buttons(&harness, "Shooting, 10:00–12:00, B, Event")[0].click();
    harness.run();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    title.focus();
    title.type_text(" im Freien");
    harness.run();
    save(&mut harness);
    let saved = worker.commands();
    let edited = saved.iter().find_map(|command| match command {
        StoreCommand::SaveEntry { entry, .. } => Some(entry.details.clone()),
        _ => None,
    });
    let edited = edited.unwrap();
    assert_ne!(edited, shooting().details);
    // The worker confirms the save (the sheet closes) but its lists have not arrived yet.
    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::test_support::saved_entry()),
    ));
    harness.run();

    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "14:30"),
    );
    drag(&mut harness, from, to);

    let expected = NewEntry {
        studio: shooting().studio,
        kind: shooting().kind,
        time: range(TODAY, "13:30", "15:30"),
        link: shooting().link,
        details: edited,
    };
    let commands: Vec<_> = worker
        .commands()
        .into_iter()
        .filter(|command| !matches!(command, StoreCommand::Watch(_)))
        .collect();
    assert_eq!(
        commands,
        [StoreCommand::UpdateEntry(shooting().id, Box::new(expected), TODAY)]
    );
}

#[test]
fn the_moved_entry_takes_its_place_in_the_order_the_worker_sends() {
    let same_start = entry(3, 1, TODAY, "14:00", "15:00", "Low id", None);
    let later = entry(9, 1, TODAY, "14:00", "15:00", "High id", None);
    let (mut harness, _worker) = app_showing(vec![shooting(), same_start.clone(), later.clone()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:30"),
        point(&harness, "Mo 14.12.", "14:30"),
    );

    drag(&mut harness, from, to);

    let ids: Vec<EntryId> = harness.state().entries().iter().map(|entry| entry.id).collect();
    assert_eq!(ids, [same_start.id, entry_id(7), later.id]);
}

#[test]
fn a_drop_on_the_entries_own_place_sends_nothing() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let from = point(&harness, "Mo 14.12.", "11:00");

    press_and_move(&mut harness, from, from + vec2(20.0, 60.0));
    oh3_ui::test_support::move_to(&mut harness, from + vec2(20.0, 0.0));
    pointer_button(&mut harness, from + vec2(20.0, 0.0), false);

    assert_eq!(worker.commands(), []);
    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn an_entry_across_midnight_neither_moves_nor_selects_a_range_but_still_opens() {
    let across = entry_between(7, 2, (TODAY, "20:00"), (date(2026, 12, 15), "02:00"), "Nacht", None);
    let (mut harness, worker) = app_showing(vec![across.clone()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "21:30"),
        point(&harness, "Mi 16.12.", "12:00"),
    );

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), []);
    assert_eq!(harness.state().entries(), [across]);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");

    click(&mut harness, "Nacht, 20:00–24:00, B");

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
}

#[rstest::rstest]
#[case::top("10:03", "08:33", "08:30", "12:00")]
#[case::bottom("11:57", "13:12", "10:00", "13:15")]
fn a_drag_on_an_edge_sends_the_new_start_or_end_and_nothing_else(
    #[case] press: &str,
    #[case] drop: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", press), point(&harness, "Do 17.12.", drop));

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), [update(range(TODAY, start, end))]);
    let label = format!("Shooting, {start}–{end}, B, Event");
    assert!(block_in(&harness, &label, "Mo 14.12."), "{label} not on Monday");
}

/// The app with [`shooting`]'s edit sheet open, " im Freien" typed in the title and Save pressed: the calendar shows the
/// edit while the save waits. The commands so far are drained.
fn saving_an_edit() -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    content_buttons(&harness, "Shooting, 10:00–12:00, B, Event")[0].click();
    harness.run();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel");
    title.focus();
    title.type_text(" im Freien");
    harness.run();
    save(&mut harness);
    worker.commands();
    assert_eq!(
        harness.state().entries()[0].details.title(),
        "Shooting im Freien",
        "setup"
    );
    (harness, worker)
}

fn refused() -> oh3_ui::store::Failure {
    oh3_ui::store::Failure::new(oh3_ui::store::FailureKind::Save, "database is locked")
}

#[test]
fn an_edit_the_worker_never_answered_is_taken_back_when_the_worker_is_gone() {
    let (mut harness, worker) = saving_an_edit();

    drop(worker);
    harness.run();
    click(&mut harness, "Abbrechen");

    assert_eq!(harness.state().entries(), [shooting()]);
}

#[test]
fn an_entry_dragged_without_a_worker_goes_back_with_the_banner() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Do 17.12.", "14:10"),
    );
    drop(worker);

    drag(&mut harness, from, to);

    assert_eq!(harness.state().entries(), [shooting()]);
    assert!(block_in(&harness, "Shooting, 10:00–12:00, B, Event", "Mo 14.12."));
    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
}

#[test]
fn a_refused_edit_is_taken_back_even_when_no_list_follows() {
    let (mut harness, worker) = saving_an_edit();

    worker.emit(StoreEvent::Saved(oh3_ui::store::SaveId(1), Err(refused())));
    worker.emit(StoreEvent::Failed(oh3_ui::store::Failure::new(
        oh3_ui::store::FailureKind::Load,
        "cannot read",
    )));
    harness.run();
    click(&mut harness, "Abbrechen");

    assert_eq!(harness.state().entries(), [shooting()]);
}

#[test]
fn a_confirmed_edit_stays_shown_until_the_list_comes() {
    let (mut harness, worker) = saving_an_edit();

    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::test_support::saved_entry()),
    ));
    harness.run();

    assert_eq!(harness.state().entries()[0].details.title(), "Shooting im Freien");
}

#[test]
fn a_refused_edit_of_an_entry_that_left_the_list_brings_nothing_back() {
    let (mut harness, worker) = saving_an_edit();

    let with_sheet_day = Watch {
        sheet_day: Some(super::app::day_of(TODAY)),
        ..week_watch()
    };
    answer(&mut harness, &worker, with_sheet_day, Vec::new());
    worker.emit(StoreEvent::Saved(oh3_ui::store::SaveId(1), Err(refused())));
    harness.run();

    assert_eq!(harness.state().entries(), []);
}
