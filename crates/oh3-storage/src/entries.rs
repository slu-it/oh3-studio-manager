//! The `calendar_entries` table: every entry of every studio, with its time, type, details, and who it is for.

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    Booking, BookingId, BookingStatus, CalendarEntry, CustomerId, EntryDetails, EntryId, EntryLink, EntryTypeId,
    NewEntry, RawDetails, StudioId, TimeRange, entry_upcoming_for, local,
};
use rusqlite::{Connection, OptionalExtension, ToSql};

use crate::bookings::active_booking;
use crate::customers::{ensure_active, ensure_not_for_deleted};
use crate::database::query;
use crate::{Database, StorageError};

/// The longest an entry can last, in seconds: it lies within one Berlin day (ADR 0013), and the fall-back day has
/// 25 hours. The table's CHECK (`ends_at - starts_at <= 90000`) holds every stored entry to it.
const MAX_ENTRY_SECONDS: i64 = 90_000;

/// The columns [`Stored::read`] takes, in its order.
const COLUMNS: &str = "id, studio_id, type_id, starts_at, ends_at, title, note, customer_id, booking_id";

/// The condition and order of [`Database::entries_in`]: the entries that share time with the range [?2, ?1), starting
/// before its end and ending after its start. ?3 is the range's start minus [`MAX_ENTRY_SECONDS`]: an entry that ends
/// after the start began after ?3, and this lower bound lets the start index skip the history before it instead of
/// walking it. The entries of an archived booking and of one with the status ?4 (cancelled) are left out: they take up
/// no time ([`BookingStatus::occupies`]).
const IN_RANGE: &str = "starts_at < ?1 AND ends_at > ?2 AND starts_at > ?3
        AND NOT EXISTS (SELECT 1 FROM bookings
            WHERE bookings.id = booking_id AND (bookings.archived_at IS NOT NULL OR bookings.status = ?4))
    ORDER BY starts_at, id";

/// The condition and order of [`Database::entries_of_booking`]: every entry of booking ?1, unless that is archived.
const OF_BOOKING: &str = "booking_id = ?1
        AND EXISTS (SELECT 1 FROM bookings WHERE bookings.id = ?1 AND bookings.archived_at IS NULL)
    ORDER BY starts_at, id";

/// The condition and order of [`Database::entries_of_customer`]: every standalone entry of customer ?1 and every entry
/// of a booking of theirs that is neither archived nor of the status ?2 (cancelled).
const OF_CUSTOMER: &str = "(customer_id = ?1 OR booking_id IN (SELECT id FROM bookings
            WHERE customer_id = ?1 AND archived_at IS NULL AND status <> ?2))
    ORDER BY starts_at, id";

/// The statement that reads the entries with `condition`.
fn select(condition: &str) -> String {
    format!("SELECT {COLUMNS} FROM calendar_entries WHERE {condition}")
}

/// An entry row as stored, before it is checked.
struct Stored {
    id: EntryId,
    studio: StudioId,
    kind: Option<EntryTypeId>,
    starts_at: i64,
    ends_at: i64,
    customer: Option<CustomerId>,
    booking: Option<BookingId>,
    details: RawDetails,
}

impl Stored {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Stored> {
        Ok(Stored {
            id: EntryId(row.get(0)?),
            studio: StudioId(row.get(1)?),
            kind: row.get::<_, Option<_>>(2)?.map(EntryTypeId),
            starts_at: row.get(3)?,
            ends_at: row.get(4)?,
            details: RawDetails {
                title: row.get(5)?,
                note: row.get(6)?,
            },
            customer: row.get::<_, Option<_>>(7)?.map(CustomerId),
            booking: row.get::<_, Option<_>>(8)?.map(BookingId),
        })
    }

    /// Checks the row like the app checks a new entry.
    fn entry(self) -> Result<CalendarEntry, StorageError> {
        let id = self.id;
        let invalid = |reason: String| StorageError::InvalidEntry { id, reason };
        let time = stored_time(id, (self.starts_at, self.ends_at))?;
        // DetailErrors has no Display; its Debug names every field and what is wrong with it.
        let details = EntryDetails::parse(&self.details).map_err(|errors| invalid(format!("{errors:?}")))?;
        let link = match (self.customer, self.booking) {
            (customer, None) => EntryLink::Standalone(customer),
            (None, Some(booking)) => EntryLink::Booking(booking),
            (Some(_), Some(_)) => return Err(invalid("it has both a customer and a booking".to_owned())),
        };
        Ok(CalendarEntry {
            id,
            studio: self.studio,
            kind: self.kind,
            time,
            link,
            details,
        })
    }
}

/// The time of entry `id` from its stored seconds (start, end), checked.
pub(crate) fn stored_time(id: EntryId, (starts_at, ends_at): (i64, i64)) -> Result<TimeRange, StorageError> {
    let invalid = |reason: String| StorageError::InvalidEntry { id, reason };
    let start = Timestamp::from_second(starts_at).map_err(|err| invalid(err.to_string()))?;
    let end = Timestamp::from_second(ends_at).map_err(|err| invalid(err.to_string()))?;
    TimeRange::new(start, end).ok_or_else(|| invalid("the end is not after the start".to_owned()))
}

/// Checks and collects the rows of a query for entries.
fn checked(rows: impl Iterator<Item = rusqlite::Result<Stored>>) -> Result<Vec<CalendarEntry>, StorageError> {
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row.map_err(query)?.entry()?);
    }
    Ok(entries)
}

/// The values of the columns `customer_id` and `booking_id` for `link`.
fn link_columns(link: EntryLink) -> (Option<CustomerId>, Option<BookingId>) {
    match link {
        EntryLink::Standalone(customer) => (customer, None),
        EntryLink::Booking(booking) => (None, Some(booking)),
    }
}

/// Turns the number of rows a statement on one entry changed into [`StorageError::EntryNotFound`] if it was none.
fn found(changed: usize, id: EntryId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::EntryNotFound { id });
    }
    Ok(())
}

/// Whether `table` has a row with `id`.
fn exists(conn: &Connection, table: &'static str, id: impl ToSql) -> Result<bool, StorageError> {
    conn.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"),
        [id],
        |row| row.get(0),
    )
    .map_err(query)
}

/// Fails if the studio or the type of `entry` is not stored. A clearer error than the foreign key's, which does
/// not say which reference failed.
fn ensure_references(conn: &Connection, entry: &NewEntry) -> Result<(), StorageError> {
    if !exists(conn, "studios", entry.studio.0)? {
        return Err(StorageError::StudioNotFound { id: entry.studio });
    }
    if let Some(kind) = entry.kind
        && !exists(conn, "entry_types", kind.0)?
    {
        return Err(StorageError::EntryTypeNotFound { id: kind });
    }
    Ok(())
}

/// A stored entry about to change: what the change is checked by.
struct Before {
    time: TimeRange,
    link: EntryLink,
    /// The booking it is part of.
    booking: Option<Booking>,
}

impl Before {
    /// The entry `id`. Fails with [`StorageError::EntryNotFound`] if it is not stored or its booking is archived: such an
    /// entry is archived with it, and a change could bring it back.
    fn read(conn: &Connection, id: EntryId) -> Result<Before, StorageError> {
        let row = conn
            .query_row(
                "SELECT starts_at, ends_at, customer_id, booking_id FROM calendar_entries WHERE id = ?1",
                [id.0],
                |row| {
                    let seconds = (row.get(0)?, row.get(1)?);
                    let customer = row.get::<_, Option<_>>(2)?.map(CustomerId);
                    let booking = row.get::<_, Option<_>>(3)?.map(BookingId);
                    Ok((seconds, customer, booking))
                },
            )
            .optional()
            .map_err(query)?;
        let (seconds, customer, booking) = row.ok_or(StorageError::EntryNotFound { id })?;
        let link = booking.map_or(EntryLink::Standalone(customer), EntryLink::Booking);
        let booking = booking.map(|booking| active_booking(conn, booking)).transpose();
        let booking = booking.map_err(|err| match err {
            StorageError::BookingNotFound { .. } => StorageError::EntryNotFound { id },
            err => err,
        })?;
        Ok(Before {
            time: stored_time(id, seconds)?,
            link,
            booking,
        })
    }

    /// The customer it is for: its own or its booking's.
    fn customer(&self) -> Option<CustomerId> {
        match self.link {
            EntryLink::Standalone(customer) => customer,
            EntryLink::Booking(_) => self.booking.as_ref().map(|booking| booking.customer),
        }
    }

    /// The customer it is upcoming for.
    fn upcoming_for(&self, today: Date) -> Option<CustomerId> {
        entry_upcoming_for(self.link, &self.time, self.booking.as_ref(), today)
    }
}

/// Fails if an entry at `time` cannot have `link`: its booking is missing, archived or on another day, its customer is
/// missing or archived, or it would be an upcoming one (`today`: the Berlin date) of an archived customer
/// ([`ensure_not_for_deleted`]). `before` is the entry as it is stored, if it is: it may stay with the archived customer it
/// is for, and be upcoming for them if it was.
fn ensure_link(
    conn: &Connection,
    link: EntryLink,
    time: &TimeRange,
    before: Option<&Before>,
    today: Date,
) -> Result<(), StorageError> {
    let booking = match link {
        EntryLink::Standalone(customer) => {
            let kept = before.and_then(Before::customer);
            if let Some(customer) = customer.filter(|customer| kept != Some(*customer)) {
                ensure_active(conn, customer)?;
            }
            None
        }
        EntryLink::Booking(booking) => {
            let booking = active_booking(conn, booking)?;
            if local(time.start()).0 != booking.day {
                return Err(StorageError::EntryNotOnBookingDay { day: booking.day });
            }
            Some(booking)
        }
    };
    let upcoming_before = before.and_then(|before| before.upcoming_for(today));
    let upcoming_after = entry_upcoming_for(link, time, booking.as_ref(), today);
    ensure_not_for_deleted(conn, upcoming_before, upcoming_after)
}

impl Database {
    /// Every entry that shares time with `range` (entries that only touch it are left out), earliest start first,
    /// without those of cancelled and archived bookings. The range is compared in whole seconds; a fraction is
    /// truncated.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidEntry`] if a stored entry breaks the entry rules.
    pub fn entries_in(&self, range: &TimeRange) -> Result<Vec<CalendarEntry>, StorageError> {
        let mut stmt = self.conn.prepare(&select(IN_RANGE)).map_err(query)?;
        let rows = stmt
            .query_map(
                (
                    range.end().as_second(),
                    range.start().as_second(),
                    range.start().as_second() - MAX_ENTRY_SECONDS,
                    BookingStatus::Cancelled.key(),
                ),
                Stored::read,
            )
            .map_err(query)?;
        checked(rows)
    }

    /// Stores a new entry under a new id. Its times are stored in whole seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`], [`StorageError::EntryTypeNotFound`] if its studio or type is not stored;
    /// [`StorageError::BookingNotFound`] if its booking is not stored or archived,
    /// [`StorageError::EntryNotOnBookingDay`] if it starts on another day (in Berlin) than its booking,
    /// [`StorageError::CustomerNotFound`] if its own customer is not stored or archived,
    /// [`StorageError::UpcomingForDeletedCustomer`] if its booking is an upcoming one (`today`: the Berlin date) of an
    /// archived customer (nothing written in these cases); [`StorageError::InvalidBooking`], [`StorageError::Query`].
    pub fn add_entry(&self, entry: &NewEntry, today: Date) -> Result<CalendarEntry, StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, entry)?;
        ensure_link(&tx, entry.link, &entry.time, None, today)?;
        let id = EntryId::new();
        let details = &entry.details;
        let (customer, booking) = link_columns(entry.link);
        tx.execute(
            "INSERT INTO calendar_entries (id, studio_id, type_id, starts_at, ends_at, title, note,
                    customer_id, booking_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                id.0,
                entry.studio.0,
                entry.kind.map(|kind| kind.0),
                entry.time.start().as_second(),
                entry.time.end().as_second(),
                details.title(),
                details.note(),
                customer.map(|id| id.0),
                booking.map(|id| id.0),
            ],
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(CalendarEntry {
            id,
            studio: entry.studio,
            kind: entry.kind,
            time: entry.time,
            link: entry.link,
            details: entry.details.clone(),
        })
    }

    /// Gives entry `id` every value of `entry`: studio, type, time, link and details. Its times are stored in whole
    /// seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::EntryNotFound`] if there is none or its booking is archived, and those of
    /// [`Database::add_entry`], except that its own customer may be archived if the entry was for that customer before,
    /// itself or through its booking; upcoming for them only if it was so before; and
    /// [`StorageError::InvalidEntry`] if the stored entry breaks the entry rules. Nothing changed in these cases.
    pub fn update_entry(&self, id: EntryId, entry: &NewEntry, today: Date) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, entry)?;
        let before = Before::read(&tx, id)?;
        ensure_link(&tx, entry.link, &entry.time, Some(&before), today)?;
        let details = &entry.details;
        let (customer, booking) = link_columns(entry.link);
        tx.execute(
            "UPDATE calendar_entries SET studio_id = ?2, type_id = ?3, starts_at = ?4, ends_at = ?5,
                    title = ?6, note = ?7, customer_id = ?8, booking_id = ?9
                 WHERE id = ?1",
            rusqlite::params![
                id.0,
                entry.studio.0,
                entry.kind.map(|kind| kind.0),
                entry.time.start().as_second(),
                entry.time.end().as_second(),
                details.title(),
                details.note(),
                customer.map(|id| id.0),
                booking.map(|id| id.0),
            ],
        )
        .map_err(query)?;
        tx.commit().map_err(query)
    }

    /// Makes entry `id` part of `booking` and changes nothing else.
    ///
    /// # Errors
    /// [`StorageError::EntryNotFound`] if there is none or it is in an archived booking,
    /// [`StorageError::BookingNotFound`] if there is no such booking or it is archived,
    /// [`StorageError::EntryNotOnBookingDay`] if the entry starts on another day,
    /// [`StorageError::UpcomingForDeletedCustomer`] if the booking is an upcoming one (`today`: the Berlin date) of an
    /// archived customer for whom the entry was not upcoming before (nothing changed in these cases),
    /// [`StorageError::InvalidEntry`], [`StorageError::InvalidBooking`], [`StorageError::Query`].
    pub fn link_entry(&self, id: EntryId, booking: BookingId, today: Date) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let before = Before::read(&tx, id)?;
        ensure_link(&tx, EntryLink::Booking(booking), &before.time, Some(&before), today)?;
        tx.execute(
            "UPDATE calendar_entries SET customer_id = NULL, booking_id = ?2 WHERE id = ?1",
            (id.0, booking.0),
        )
        .map_err(query)?;
        tx.commit().map_err(query)
    }

    /// Every entry of `booking`, whatever its status, earliest start first; none for an unknown or archived booking.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidEntry`] if a stored entry breaks the entry rules.
    pub fn entries_of_booking(&self, booking: BookingId) -> Result<Vec<CalendarEntry>, StorageError> {
        let mut stmt = self.conn.prepare(&select(OF_BOOKING)).map_err(query)?;
        let rows = stmt.query_map([booking.0], Stored::read).map_err(query)?;
        checked(rows)
    }

    /// Every standalone entry of `customer` and every entry of their bookings that are neither cancelled nor archived,
    /// earliest start first, then by id; none for an unknown customer.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidEntry`] if a stored entry breaks the entry rules.
    pub fn entries_of_customer(&self, customer: CustomerId) -> Result<Vec<CalendarEntry>, StorageError> {
        let mut stmt = self.conn.prepare(&select(OF_CUSTOMER)).map_err(query)?;
        let rows = stmt
            .query_map((customer.0, BookingStatus::Cancelled.key()), Stored::read)
            .map_err(query)?;
        checked(rows)
    }

    /// Deletes entry `id`, also one of an archived booking.
    ///
    /// # Errors
    /// [`StorageError::EntryNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_entry(&self, id: EntryId) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute("DELETE FROM calendar_entries WHERE id = ?1", [id.0])
            .map_err(query)?;
        found(changed, id)
    }

    /// How many entries studio `id` has; 0 for an unknown studio.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn entry_count_for_studio(&self, id: StudioId) -> Result<u64, StorageError> {
        self.count("SELECT count(*) FROM calendar_entries WHERE studio_id = ?1", id.0)
    }

    /// How many entries have type `id`; 0 for an unknown type.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn entry_count_for_type(&self, id: EntryTypeId) -> Result<u64, StorageError> {
        self.count("SELECT count(*) FROM calendar_entries WHERE type_id = ?1", id.0)
    }

    /// The count a `SELECT count(*)` statement with one parameter returns.
    fn count(&self, sql: &str, param: impl ToSql) -> Result<u64, StorageError> {
        let count: i64 = self.conn.query_row(sql, [param], |row| row.get(0)).map_err(query)?;
        // count(*) is never negative.
        Ok(count.unsigned_abs())
    }
}

#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod rebuild_tests;
#[cfg(test)]
mod tests;
