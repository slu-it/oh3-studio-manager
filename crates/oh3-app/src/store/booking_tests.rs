//! Store tests for bookings, linking entries and the watched booking, with a real database.

use super::entry_tests::{ATTEMPT, everything};
use super::tests::{START, TODAY, answers, events, raw, start};
use super::*;
use crate::test_support::name;
use jiff::civil::date;
use oh3_core::{BookingInfo, BookingStatus, EntryDetails, EntryLink, RawDetails};
use oh3_storage::StorageError;
use rstest::rstest;
use std::sync::mpsc::Receiver;

/// The day of the fixture's booking.
const DAY: Date = date(2026, 3, 30);

/// An unpaid booking of `customer` on [`DAY`] without texts.
pub(super) fn new_booking(customer: CustomerId, status: BookingStatus) -> NewBooking {
    NewBooking {
        customer,
        day: DAY,
        status,
        paid: false,
        details: BookingInfo::default(),
    }
}

/// A database with one customer, one booking on [`DAY`], its entry "Teil" (10:00 UTC) and the standalone entries
/// "Allein" (12:00 UTC the same day) and "Morgen" (the next day).
struct Fixture {
    tmp: tempfile::TempDir,
    studio: StudioId,
    customer: CustomerId,
    booking: BookingId,
    part: EntryId,
    alone: EntryId,
    tomorrow: EntryId,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studio = db.add_studio(&name("S"), StudioColor::Blue).unwrap().id;
        let customer = db.add_customer(&super::customer_tests::details("Anna", "")).unwrap().id;
        let booking = db
            .add_booking(&new_booking(customer, BookingStatus::Confirmed))
            .unwrap()
            .id;
        let add = |title: &str, start: &str, link: EntryLink| {
            let start: Timestamp = start.parse().unwrap();
            let entry = NewEntry {
                studio,
                kind: None,
                time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
                link,
                details: EntryDetails::parse(&RawDetails {
                    title: title.to_owned(),
                    ..RawDetails::default()
                })
                .unwrap(),
            };
            db.add_entry(&entry, TODAY).unwrap().id
        };
        let part = add("Teil", "2026-03-30T10:00:00Z", EntryLink::Booking(booking));
        let alone = add("Allein", "2026-03-30T12:00:00Z", EntryLink::Standalone(None));
        let tomorrow = add("Morgen", "2026-03-31T12:00:00Z", EntryLink::Standalone(None));
        Fixture {
            tmp,
            studio,
            customer,
            booking,
            part,
            alone,
            tomorrow,
        }
    }

    /// Starts the worker, watches `watch` and drains what it answers.
    fn start_watching(&self, watch: Watch) -> (Store, Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, START);
        answers(&store, &signals, StoreCommand::Watch(watch));
        (store, signals)
    }

    /// A watch of all entries and of the booking.
    fn both(&self) -> Watch {
        Watch {
            booking: Some(self.booking),
            ..ranges()
        }
    }

    fn set_status(&self, status: BookingStatus) {
        let db = Database::open_in(self.tmp.path()).unwrap();
        db.update_booking(self.booking, &new_booking(self.customer, status), TODAY)
            .unwrap();
    }
}

/// A watch of all entries and no booking.
fn ranges() -> Watch {
    Watch {
        calendar: Some(everything()),
        ..Watch::default()
    }
}

fn titles(entries: &[CalendarEntry]) -> String {
    let titles: Vec<&str> = entries.iter().map(|entry| entry.details.title()).collect();
    titles.join(", ")
}

/// The events as text: the list each is and what is in it, so that a whole sequence compares at a glance.
fn outline(received: &[StoreEvent]) -> Vec<String> {
    let line = |event: &StoreEvent| match event {
        StoreEvent::Studios(studios) => format!("studios: {}", studios.len()),
        StoreEvent::EntryTypes(types) => format!("types: {}", types.len()),
        StoreEvent::Bookings(bookings) => {
            let all: Vec<String> = bookings
                .iter()
                .map(|summary| format!("{:?} with {}", summary.booking.status, summary.entries.len()))
                .collect();
            format!("bookings: {}", all.join(", "))
        }
        StoreEvent::Entries(_, entries) => format!("entries: {}", titles(entries)),
        StoreEvent::BookingEntries(_, entries) => format!("booking entries: {}", titles(entries)),
        StoreEvent::Saved(_, Ok(_)) => "saved".to_owned(),
        StoreEvent::Saved(_, Err(failure)) => format!("not saved: {:?} {}", failure.kind, failure.detail),
        StoreEvent::Failed(failure) => format!("failed: {:?} {}", failure.kind, failure.detail),
        other => format!("{other:?}"),
    };
    received.iter().map(line).collect()
}

fn save(editing: Option<BookingId>, booking: NewBooking) -> StoreCommand {
    StoreCommand::SaveBooking {
        save: ATTEMPT,
        editing,
        booking: Box::new(booking),
        today: TODAY,
    }
}

#[test]
fn a_new_booking_is_answered_with_its_id_then_bookings_and_entries_are_sent() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(ranges());

    let received = answers(
        &store,
        &signals,
        save(None, new_booking(fixture.customer, BookingStatus::Editing)),
    );

    assert_eq!(
        outline(&received),
        [
            "saved",
            "bookings: Confirmed with 1, Editing with 0",
            "entries: Teil, Allein, Morgen"
        ]
    );
    let StoreEvent::Bookings(bookings) = &received[1] else {
        unreachable!("outlined above")
    };
    let saved = SavedId::Booking(bookings[1].booking.id);
    assert_eq!(received[0], StoreEvent::Saved(ATTEMPT, Ok(saved)));
}

#[test]
fn a_cancelled_bookings_entries_leave_the_entries_and_stay_in_the_booking_entries() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());

    let received = answers(
        &store,
        &signals,
        save(
            Some(fixture.booking),
            new_booking(fixture.customer, BookingStatus::Cancelled),
        ),
    );

    assert_eq!(
        outline(&received),
        [
            "saved",
            "bookings: Cancelled with 1",
            "entries: Allein, Morgen",
            "booking entries: Teil"
        ]
    );
    let saved = SavedId::Booking(fixture.booking);
    assert_eq!(received[0], StoreEvent::Saved(ATTEMPT, Ok(saved)), "the edited booking");
    let StoreEvent::BookingEntries(of, _) = &received[3] else {
        unreachable!("outlined above")
    };
    assert_eq!(*of, fixture.booking);
}

#[test]
fn a_refused_booking_is_a_failed_answer_and_no_failure_for_the_banner() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());
    let nobody = CustomerId(uuid::Uuid::from_u128(5));

    let received = answers(
        &store,
        &signals,
        save(Some(fixture.booking), new_booking(nobody, BookingStatus::Editing)),
    );

    let error = StorageError::CustomerNotFound { id: nobody };
    assert_eq!(
        outline(&received),
        [
            format!("not saved: Save {error}").as_str(),
            "bookings: Confirmed with 1",
            "entries: Teil, Allein, Morgen",
            "booking entries: Teil"
        ]
    );
}

/// 2026-03-29 08:00:00 UTC, by the app's clock.
fn now() -> Timestamp {
    "2026-03-29T08:00:00Z".parse().unwrap()
}

#[test]
fn an_archived_booking_leaves_every_list_as_of_the_commands_time() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());

    let received = answers(&store, &signals, StoreCommand::ArchiveBooking(fixture.booking, now()));

    assert_eq!(
        outline(&received),
        ["bookings: ", "entries: Allein, Morgen", "booking entries: "]
    );
    let archived_at: i64 = raw(&fixture.tmp)
        .query_row("SELECT archived_at FROM bookings", [], |row| row.get(0))
        .unwrap();
    assert_eq!(archived_at, now().as_second());
}

#[test]
fn a_linked_entry_is_in_the_bookings_summary_and_its_entries() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());

    let received = answers(
        &store,
        &signals,
        StoreCommand::LinkEntry(fixture.alone, fixture.booking, TODAY),
    );

    assert_eq!(
        outline(&received),
        [
            "bookings: Confirmed with 2",
            "entries: Teil, Allein, Morgen",
            "booking entries: Teil, Allein"
        ]
    );
}

#[rstest]
#[case::link_an_entry_of_another_day(
    |f: &Fixture| StoreCommand::LinkEntry(f.tomorrow, f.booking, TODAY),
    StorageError::EntryNotOnBookingDay { day: DAY },
)]
#[case::archive_an_unknown_booking(
    |_: &Fixture| StoreCommand::ArchiveBooking(BookingId(uuid::Uuid::from_u128(6)), now()),
    StorageError::BookingNotFound { id: BookingId(uuid::Uuid::from_u128(6)) },
)]
fn a_failing_link_or_archive_sends_the_failure_then_the_unchanged_lists(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] error: StorageError,
) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());

    let received = answers(&store, &signals, command(&fixture));

    assert_eq!(
        outline(&received),
        [
            format!("failed: Save {error}").as_str(),
            "bookings: Confirmed with 1",
            "entries: Teil, Allein, Morgen",
            "booking entries: Teil"
        ]
    );
}

#[rstest]
#[case::delete_the_studio(
    |f: &Fixture| StoreCommand::Delete(f.studio),
    &["studios: 0", "bookings: Confirmed with 0", "entries: ", "booking entries: "],
)]
#[case::delete_the_bookings_entry(
    |f: &Fixture| StoreCommand::DeleteEntry(f.part),
    &["bookings: Confirmed with 0", "entries: Allein, Morgen", "booking entries: "],
)]
#[case::delete_a_type(
    |_: &Fixture| StoreCommand::DeleteType(oh3_core::SEED_ENTRY_TYPES[0].0),
    &["types: 4", "entries: Teil, Allein, Morgen", "booking entries: Teil"],
)]
fn what_changes_entries_sends_the_watched_bookings_too(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] expected: &[&str],
) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());

    let received = answers(&store, &signals, command(&fixture));

    assert_eq!(outline(&received), expected);
}

#[test]
fn a_command_while_only_a_booking_is_watched_sends_its_entries_and_no_others() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(Watch {
        booking: Some(fixture.booking),
        ..Watch::default()
    });

    let received = answers(&store, &signals, StoreCommand::DeleteEntry(fixture.alone));

    assert_eq!(
        outline(&received),
        ["bookings: Confirmed with 1", "booking entries: Teil"]
    );
}

/// The entries of the cancelled booking, only in their own event.
#[rstest]
#[case::the_booking_is_opened(|_: &Fixture| ranges(), Fixture::both, &["booking entries: Teil"])]
#[case::the_booking_is_closed(Fixture::both, |_: &Fixture| ranges(), &[])]
#[case::the_calendar_moves_behind_the_booking(
    |f: &Fixture| Watch { calendar: None, ..f.both() },
    Fixture::both,
    &["entries: Allein, Morgen"],
)]
#[case::the_sheets_day_changes(
    Fixture::both,
    |f: &Fixture| Watch { sheet_day: Some(everything()), ..f.both() },
    &["entries: Allein, Morgen"],
)]
#[case::both_change(|_: &Fixture| Watch::default(), Fixture::both, &["entries: Allein, Morgen", "booking entries: Teil"])]
#[case::the_ranges_close(Fixture::both, |f: &Fixture| Watch { calendar: None, ..f.both() }, &["entries: "])]
#[case::nothing_changes(Fixture::both, Fixture::both, &[])]
fn a_watch_is_answered_with_only_what_changed_in_it(
    #[case] before: fn(&Fixture) -> Watch,
    #[case] after: fn(&Fixture) -> Watch,
    #[case] expected: &[&str],
) {
    let fixture = Fixture::new();
    fixture.set_status(BookingStatus::Cancelled);
    let (store, signals) = fixture.start_watching(before(&fixture));

    let received = answers(&store, &signals, StoreCommand::Watch(after(&fixture)));

    assert_eq!(outline(&received), expected);
}

/// Gives a row a title longer than its rules allow; the tables do not check it, so only reading the row fails.
fn break_title(fixture: &Fixture, table: &str, id: uuid::Uuid) {
    let changed = raw(&fixture.tmp)
        .execute(
            &format!("UPDATE {table} SET title = ?2 WHERE id = ?1"),
            rusqlite::params![id, "x".repeat(101)],
        )
        .unwrap();
    assert_eq!(changed, 1, "setup");
}

#[test]
fn bookings_that_cannot_be_read_are_a_load_failure_in_their_place() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(fixture.both());
    break_title(&fixture, "bookings", fixture.booking.0);
    let error = Database::open_in(fixture.tmp.path()).unwrap().bookings().unwrap_err();

    let received = answers(&store, &signals, StoreCommand::DeleteEntry(fixture.alone));

    assert_eq!(
        outline(&received),
        [
            format!("failed: Load {error}").as_str(),
            "entries: Teil, Morgen",
            "booking entries: Teil"
        ]
    );
}

#[test]
fn entries_of_the_booking_that_cannot_be_read_are_a_load_failure_in_their_place() {
    let fixture = Fixture::new();
    // Cancelled, so that the calendar's read does not meet the broken entry.
    fixture.set_status(BookingStatus::Cancelled);
    break_title(&fixture, "calendar_entries", fixture.part.0);
    let db = Database::open_in(fixture.tmp.path()).unwrap();
    let error = db.entries_of_booking(fixture.booking).unwrap_err();
    let (store, signals) = fixture.start_watching(ranges());

    let opened = answers(&store, &signals, StoreCommand::Watch(fixture.both()));
    let changed = answers(&store, &signals, StoreCommand::DeleteEntry(fixture.alone));

    let failed = format!("failed: Load {error}");
    assert_eq!(outline(&opened), [failed.as_str()]);
    assert_eq!(
        outline(&changed),
        ["bookings: Cancelled with 1", "entries: Morgen", failed.as_str()]
    );
}
