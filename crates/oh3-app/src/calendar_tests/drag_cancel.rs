//! What ends a drag in the day and week grid without an action, what starts none, and what else the calendar does
//! meanwhile.

use super::drag_entry::app_showing;
use super::entry_sheet::{answer, week_watch};
use super::*;
use oh3_ui::test_support::{move_to, pointer_button, press_and_move};

fn shooting() -> CalendarEntry {
    entry(7, 1, TODAY, "10:00", "12:00", "Shooting", None)
}

#[test]
fn a_drag_of_an_entry_that_leaves_the_list_sends_nothing_and_opens_no_sheet() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "14:00"),
    );
    press_and_move(&mut harness, from, to);
    assert!(dragging(&harness));

    answer(&mut harness, &worker, week_watch(), Vec::new());

    assert!(!dragging(&harness), "still dragging");
    let to = point(&harness, "Mi 16.12.", "15:00");
    move_to(&mut harness, to);
    assert!(!dragging(&harness), "a new drag");
    pointer_button(&mut harness, to, false);
    assert_eq!(worker.commands(), []);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}
