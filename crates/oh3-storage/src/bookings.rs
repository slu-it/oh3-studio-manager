//! The `bookings` table: one customer, one day, any number of calendar entries (ADR 0014). Rows are never deleted.

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookedEntry, Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, CustomerId, EntryId, NewBooking,
    RawBooking, StudioId, booking_upcoming_for, moved_to_day,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction};

use crate::customers::{ensure_active, ensure_not_for_deleted};
use crate::database::query;
use crate::entries::stored_time;
use crate::{Database, StorageError};

/// A booking row as stored, before it is checked; read from [`COLUMNS`].
struct Stored {
    id: BookingId,
    customer: CustomerId,
    day: String,
    status: String,
    paid: bool,
    details: RawBooking,
}

/// The columns [`Stored::read`] takes, in its order.
const COLUMNS: &str = "id, customer_id, day, status, title, note, people, paid";

impl Stored {
    fn read(row: &Row<'_>) -> rusqlite::Result<Stored> {
        let people: Option<i64> = row.get(6)?;
        Ok(Stored {
            id: BookingId(row.get(0)?),
            customer: CustomerId(row.get(1)?),
            day: row.get(2)?,
            status: row.get(3)?,
            paid: row.get(7)?,
            details: RawBooking {
                title: row.get(4)?,
                note: row.get(5)?,
                people: people.map_or_default(|n| n.to_string()),
            },
        })
    }

    /// Checks the row like the app checks a new booking.
    fn booking(self) -> Result<Booking, StorageError> {
        let id = self.id;
        let invalid = |reason: String| StorageError::InvalidBooking { id, reason };
        let day = self.day.parse().map_err(|err| invalid(format!("the day: {err}")))?;
        let status = BookingStatus::from_key(&self.status)
            .ok_or_else(|| invalid(format!("unknown status {:?}", self.status)))?;
        // BookingErrors has no Display; its Debug names every field and what is wrong with it.
        let details = BookingInfo::parse(&self.details).map_err(|errors| invalid(format!("{errors:?}")))?;
        Ok(Booking {
            id,
            customer: self.customer,
            day,
            status,
            paid: self.paid,
            details,
        })
    }
}

/// Booking `id`; fails with [`StorageError::BookingNotFound`] if it is not stored or archived.
pub(crate) fn active_booking(conn: &Connection, id: BookingId) -> Result<Booking, StorageError> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM bookings WHERE id = ?1 AND archived_at IS NULL"),
        [id.0],
        Stored::read,
    )
    .optional()
    .map_err(query)?
    .ok_or(StorageError::BookingNotFound { id })?
    .booking()
}

/// The entries of every booking that is not archived, by booking, each list by start and id.
fn booked_entries(conn: &Connection) -> Result<HashMap<BookingId, Vec<BookedEntry>>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT e.booking_id, e.id, e.studio_id, e.starts_at, e.ends_at
                FROM calendar_entries AS e JOIN bookings AS b ON b.id = e.booking_id
                WHERE b.archived_at IS NULL
                ORDER BY e.starts_at, e.id",
        )
        .map_err(query)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                BookingId(row.get(0)?),
                EntryId(row.get(1)?),
                StudioId(row.get(2)?),
                (row.get(3)?, row.get(4)?),
            ))
        })
        .map_err(query)?;
    let mut entries: HashMap<BookingId, Vec<BookedEntry>> = HashMap::new();
    for row in rows {
        let (booking, id, studio, seconds) = row.map_err(query)?;
        let time = stored_time(id, seconds)?;
        entries
            .entry(booking)
            .or_default()
            .push(BookedEntry { id, studio, time });
    }
    Ok(entries)
}

/// Moves every entry of booking `id` to `to` ([`moved_to_day`]), or fails with [`StorageError::EntryCannotMove`].
fn move_entries(tx: &Transaction<'_>, id: BookingId, to: Date) -> Result<(), StorageError> {
    let stored: Vec<(EntryId, (i64, i64))> = tx
        .prepare("SELECT id, starts_at, ends_at FROM calendar_entries WHERE booking_id = ?1")
        .map_err(query)?
        .query_map([id.0], |row| Ok((EntryId(row.get(0)?), (row.get(1)?, row.get(2)?))))
        .map_err(query)?
        .collect::<Result<_, _>>()
        .map_err(query)?;
    let mut update = tx
        .prepare("UPDATE calendar_entries SET starts_at = ?2, ends_at = ?3 WHERE id = ?1")
        .map_err(query)?;
    for (entry, seconds) in stored {
        let moved = moved_to_day(&stored_time(entry, seconds)?, to)
            .ok_or(StorageError::EntryCannotMove { id: entry, day: to })?;
        update
            .execute((entry.0, moved.start().as_second(), moved.end().as_second()))
            .map_err(query)?;
    }
    Ok(())
}

impl Database {
    /// All bookings that are not archived, cancelled ones included, by day and id, each with its entries, earliest
    /// start first.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidBooking`] or [`StorageError::InvalidEntry`] if a stored booking
    /// or one of its entries breaks the rules.
    pub fn bookings(&self) -> Result<Vec<BookingSummary>, StorageError> {
        // One transaction, so that both queries see the same bookings.
        let tx = self.read_transaction()?;
        let mut entries = booked_entries(&tx)?;
        let mut stmt = tx
            .prepare(&format!(
                "SELECT {COLUMNS} FROM bookings WHERE archived_at IS NULL ORDER BY day, id"
            ))
            .map_err(query)?;
        let rows = stmt.query_map([], Stored::read).map_err(query)?;
        let mut bookings = Vec::new();
        for row in rows {
            let booking = row.map_err(query)?.booking()?;
            let entries = entries.remove(&booking.id).unwrap_or_default();
            bookings.push(BookingSummary { booking, entries });
        }
        Ok(bookings)
    }

    /// Stores a new booking under a new id.
    ///
    /// # Errors
    /// [`StorageError::CustomerNotFound`] if its customer is not stored or archived (nothing written),
    /// [`StorageError::Query`].
    pub fn add_booking(&self, booking: &NewBooking) -> Result<Booking, StorageError> {
        let tx = self.write_transaction()?;
        ensure_active(&tx, booking.customer)?;
        let id = BookingId::new();
        let details = &booking.details;
        tx.execute(
            "INSERT INTO bookings (id, customer_id, day, status, title, note, people, paid)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            (
                id.0,
                booking.customer.0,
                booking.day.to_string(),
                booking.status.key(),
                details.title(),
                details.note(),
                details.people(),
                booking.paid,
            ),
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(Booking {
            id,
            customer: booking.customer,
            day: booking.day,
            status: booking.status,
            paid: booking.paid,
            details: booking.details.clone(),
        })
    }

    /// Gives booking `id` every value of `booking`. On another day than before, its entries move there too, at the same
    /// times on the Berlin wall clock.
    ///
    /// # Errors
    /// [`StorageError::BookingNotFound`] if there is none or it is archived, [`StorageError::CustomerNotFound`] if the
    /// customer is not stored, or archived and not the one it had, [`StorageError::UpcomingForDeletedCustomer`] if the
    /// booking would become an upcoming one (`today`: the Berlin date) of an archived customer, which it was not before,
    /// [`StorageError::EntryCannotMove`] for an entry whose times do not fit on the new day (nothing changed in these
    /// cases), [`StorageError::InvalidBooking`], [`StorageError::InvalidEntry`], [`StorageError::Query`].
    pub fn update_booking(&self, id: BookingId, booking: &NewBooking, today: Date) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let before = active_booking(&tx, id)?;
        if booking.customer != before.customer {
            ensure_active(&tx, booking.customer)?;
        }
        ensure_not_for_deleted(
            &tx,
            booking_upcoming_for(before.customer, before.status, before.day, today),
            booking_upcoming_for(booking.customer, booking.status, booking.day, today),
        )?;
        let details = &booking.details;
        tx.execute(
            "UPDATE bookings SET customer_id = ?2, day = ?3, status = ?4, title = ?5, note = ?6, people = ?7, paid = ?8
                 WHERE id = ?1",
            (
                id.0,
                booking.customer.0,
                booking.day.to_string(),
                booking.status.key(),
                details.title(),
                details.note(),
                details.people(),
                booking.paid,
            ),
        )
        .map_err(query)?;
        if booking.day != before.day {
            move_entries(&tx, id, booking.day)?;
        }
        tx.commit().map_err(query)
    }

    /// Archives booking `id` as of `now`: the row and its entries stay stored and are no longer read.
    ///
    /// # Errors
    /// [`StorageError::BookingNotFound`] if there is none or it is archived already (nothing changed),
    /// [`StorageError::Query`].
    pub fn archive_booking(&self, id: BookingId, now: Timestamp) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute(
                "UPDATE bookings SET archived_at = ?2 WHERE id = ?1 AND archived_at IS NULL",
                (id.0, now.as_second()),
            )
            .map_err(query)?;
        if changed == 0 {
            return Err(StorageError::BookingNotFound { id });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
