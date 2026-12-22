//! The table of ADR 0008: the lists each command may have changed.

use super::List::{Bookings, Customers, Entries, Planning, Studios, Types};
use super::*;
use crate::store::booking_tests::new_booking;
use crate::store::customer_tests::details;
use crate::store::{CountOf, SaveId, Watch};
use crate::test_support::{id, name, type_fields, type_id};
use jiff::Timestamp;
use jiff::civil::{Weekday, date};
use oh3_core::{BookingId, BookingStatus, CustomerId, EntryDetails, EntryId, EntryLink, NewEntry, StudioColor};
use oh3_core::{BreakLength, PeopleWorking, TypePattern};
use uuid::Uuid;

/// The place of `command`'s kind among [`KINDS`]. Exhaustive: a new command does not compile until it has a number, and
/// the test fails until it has a row.
fn kind(command: &StoreCommand) -> usize {
    match command {
        StoreCommand::Add(..) => 0,
        StoreCommand::Update(..) => 1,
        StoreCommand::Delete(_) => 2,
        StoreCommand::Reorder(_) => 3,
        StoreCommand::AddType(..) => 4,
        StoreCommand::UpdateType(..) => 5,
        StoreCommand::DeleteType(_) => 6,
        StoreCommand::ReorderTypes(_) => 7,
        StoreCommand::SaveEntry { .. } => 8,
        StoreCommand::UpdateEntry(..) => 9,
        StoreCommand::DeleteEntry(_) => 10,
        StoreCommand::LinkEntry(..) => 11,
        StoreCommand::SaveCustomer { .. } => 12,
        StoreCommand::ArchiveCustomer(..) => 13,
        StoreCommand::SaveBooking { .. } => 14,
        StoreCommand::ArchiveBooking(..) => 15,
        StoreCommand::Watch(_) => 16,
        StoreCommand::CountEntries(_) => 17,
        StoreCommand::CheckCustomer(..) => 18,
        StoreCommand::SetPeopleWorking(_) => 19,
        StoreCommand::SetBreakLength(_) => 20,
        StoreCommand::PublicCalendar { .. } => 21,
        StoreCommand::SetRestDay { .. } => 22,
    }
}

/// How many numbers [`kind`] gives.
const KINDS: usize = 23;

#[test]
fn every_command_names_the_lists_it_may_have_changed() {
    let entry = || {
        Box::new(NewEntry {
            studio: id(1),
            kind: None,
            time: oh3_core::day_range(date(2026, 3, 30)),
            link: EntryLink::Standalone(None),
            details: EntryDetails::default(),
        })
    };
    let (entry_id, customer, booking) = (
        EntryId(Uuid::from_u128(1)),
        CustomerId(Uuid::from_u128(2)),
        BookingId(Uuid::from_u128(3)),
    );
    let save = SaveId(1);
    let (today, now) = (date(2026, 3, 30), Timestamp::UNIX_EPOCH);
    let table: [(StoreCommand, &[List]); KINDS] = [
        (StoreCommand::Add(name("A"), StudioColor::Blue), &[Studios]),
        (StoreCommand::Update(id(1), name("A"), StudioColor::Blue), &[Studios]),
        (StoreCommand::Delete(id(1)), &[Studios, Bookings, Entries]),
        (StoreCommand::Reorder(vec![id(1)]), &[Studios]),
        (
            StoreCommand::AddType(type_fields("T", TypePattern::Plain, false)),
            &[Types],
        ),
        (
            StoreCommand::UpdateType(type_id(1), type_fields("T", TypePattern::Plain, false)),
            &[Types],
        ),
        (StoreCommand::DeleteType(type_id(1)), &[Types, Entries]),
        (StoreCommand::ReorderTypes(vec![type_id(1)]), &[Types]),
        (
            StoreCommand::SaveEntry {
                save,
                editing: None,
                entry: entry(),
                today,
            },
            &[Bookings, Entries],
        ),
        (
            StoreCommand::UpdateEntry(entry_id, entry(), today),
            &[Bookings, Entries],
        ),
        (StoreCommand::DeleteEntry(entry_id), &[Bookings, Entries]),
        (StoreCommand::LinkEntry(entry_id, booking, today), &[Bookings, Entries]),
        (
            StoreCommand::SaveCustomer {
                save,
                editing: None,
                customer: Box::new(details("K", "")),
            },
            &[Customers],
        ),
        (StoreCommand::ArchiveCustomer(customer, today, now), &[Customers]),
        (
            StoreCommand::SaveBooking {
                save,
                editing: None,
                booking: Box::new(new_booking(customer, BookingStatus::Confirmed)),
                today,
            },
            &[Bookings, Entries],
        ),
        (StoreCommand::ArchiveBooking(booking, now), &[Bookings, Entries]),
        (StoreCommand::Watch(Watch::default()), &[]),
        (StoreCommand::CountEntries(CountOf::Studio(id(1))), &[]),
        (StoreCommand::CheckCustomer(customer, today), &[]),
        (StoreCommand::SetPeopleWorking(PeopleWorking::MAX), &[Planning]),
        (StoreCommand::SetBreakLength(BreakLength::MAX), &[Planning]),
        (StoreCommand::PublicCalendar { today }, &[]),
        (
            StoreCommand::SetRestDay {
                day: Weekday::Monday,
                rest: true,
            },
            &[Planning],
        ),
    ];

    for (number, (command, lists)) in table.iter().enumerate() {
        assert_eq!(kind(command), number, "a row per command, in order: {command:?}");
        assert_eq!(changes(command), *lists, "{command:?}");
    }
}
