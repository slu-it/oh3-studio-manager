//! Dragging an entry while its booking is watched too: it is in two of the app's lists.

use super::drag::point;
use super::drag_entry::{app_showing, range, shooting};
use super::entry_sheet::week_watch;
use super::*;
use crate::store::{StoreCommand, StoreEvent, Watch};
use crate::test_support::drag;
use oh3_core::{BookingId, EntryLink};

#[test]
fn a_dropped_entry_is_at_its_new_time_at_once_in_the_calendars_and_the_bookings_list() {
    let EntryLink::Booking(booking) = shooting().link else {
        panic!("setup: the entry is part of a booking")
    };
    let booking: BookingId = booking;
    let mut later = entry(8, 1, TODAY, "12:00", "13:00", "Abbau", None);
    later.link = EntryLink::Booking(booking);
    let both = vec![shooting(), later.clone()];
    let (mut harness, worker) = app_showing(both.clone());
    let watch = Watch {
        booking: Some(booking),
        ..week_watch()
    };
    harness.state_mut().watch(watch);
    worker.emit(StoreEvent::BookingEntries(booking, both.clone()));
    harness.run();
    assert_eq!(worker.commands(), [StoreCommand::Watch(watch)], "setup");
    assert_eq!(harness.state().booking_entries(), both, "setup");
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Mo 14.12.", "14:10"),
    );

    drag(&mut harness, from, to);

    // The worker has not answered.
    let moved = CalendarEntry {
        time: range(TODAY, "13:30", "15:30"),
        ..shooting()
    };
    let shown = [later, moved];
    assert_eq!(harness.state().entries(), shown);
    assert_eq!(harness.state().booking_entries(), shown);
}
