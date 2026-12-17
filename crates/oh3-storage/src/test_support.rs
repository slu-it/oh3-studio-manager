//! What the tests of the tables share: a database in a temp dir and rows for it.

use jiff::civil::{Date, date};
use oh3_core::{
    BookingId, BookingInfo, BookingStatus, CustomerDetails, CustomerId, EntryDetails, EntryLink, EntryTypeId,
    NewBooking, NewEntry, RawBooking, RawCustomer, RawDetails, StudioColor, StudioId, StudioName, TimeRange,
};

use crate::Database;

pub(crate) fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

pub(crate) fn add_studio(db: &Database, text: &str) -> StudioId {
    db.add_studio(&StudioName::parse(text).unwrap(), StudioColor::Blue)
        .unwrap()
        .id
}

/// Stores a customer who has only a name.
pub(crate) fn add_customer(db: &Database, name: &str) -> CustomerId {
    let raw = RawCustomer {
        name: name.to_owned(),
        ..RawCustomer::default()
    };
    db.add_customer(&CustomerDetails::parse(&raw).unwrap()).unwrap().id
}

/// The day of [`ten_to_eleven`].
pub(crate) const DAY: Date = date(2026, 3, 30);

/// Today, for the writes that ask: the day of the entries, so all of them are upcoming.
pub(crate) const TODAY: Date = DAY;

/// A confirmed, unpaid booking of `customer` on `day` with every text filled.
pub(crate) fn new_booking(customer: CustomerId, day: Date) -> NewBooking {
    NewBooking {
        customer,
        day,
        status: BookingStatus::Confirmed,
        paid: false,
        details: BookingInfo::parse(&RawBooking {
            title: "Hochzeit".to_owned(),
            note: "Blumen\nKerzen".to_owned(),
            people: "999".to_owned(),
        })
        .unwrap(),
    }
}

/// Stores a booking of `customer` on [`DAY`].
pub(crate) fn add_booking(db: &Database, customer: CustomerId) -> BookingId {
    db.add_booking(&new_booking(customer, DAY)).unwrap().id
}

/// Archives row `id` of `table` (`customers` or `bookings`) past the app, at second 5.
pub(crate) fn archive_raw(db: &Database, table: &str, id: impl rusqlite::ToSql) {
    let changed = db
        .connection()
        .execute(&format!("UPDATE {table} SET archived_at = 5 WHERE id = ?1"), [id])
        .unwrap();
    assert_eq!(changed, 1);
}

/// When row `id` of `table` was archived, as stored.
pub(crate) fn archived_at(db: &Database, table: &str, id: impl rusqlite::ToSql) -> Option<i64> {
    db.connection()
        .query_row(&format!("SELECT archived_at FROM {table} WHERE id = ?1"), [id], |r| {
            r.get(0)
        })
        .unwrap()
}

pub(crate) fn range(start: &str, end: &str) -> TimeRange {
    TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap()
}

/// 10:00 to 11:00 UTC on [`DAY`], 12:00 to 13:00 in Berlin.
pub(crate) fn ten_to_eleven() -> TimeRange {
    range("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z")
}

/// The whole of 2026 and a bit, so it holds every entry of these tests.
pub(crate) fn everything() -> TimeRange {
    range("2025-12-01T00:00:00Z", "2027-02-01T00:00:00Z")
}

/// Every text filled, the note with two lines.
pub(crate) fn full_details() -> EntryDetails {
    EntryDetails::parse(&RawDetails {
        title: "Hochzeit Müller".to_owned(),
        note: "Erste Zeile\nzweite Zeile".to_owned(),
    })
    .unwrap()
}

/// An entry on its own and for nobody.
pub(crate) fn new_entry(studio: StudioId, kind: Option<EntryTypeId>, time: TimeRange) -> NewEntry {
    NewEntry {
        studio,
        kind,
        time,
        link: EntryLink::Standalone(None),
        details: full_details(),
    }
}
