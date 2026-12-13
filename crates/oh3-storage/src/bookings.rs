//! The `bookings` table: every booking of every studio, with its time, type and details.

use jiff::Timestamp;
use oh3_core::{Booking, BookingDetails, BookingId, BookingTypeId, NewBooking, RawDetails, StudioId, TimeRange};
use rusqlite::{Connection, ToSql};

use crate::database::query;
use crate::{Database, StorageError};

/// The longest a booking can last, in seconds: it lies within one Berlin day (ADR 0013), and the fall-back day has
/// 25 hours. The table's CHECK (`ends_at - starts_at <= 90000`) holds every stored booking to it.
const MAX_BOOKING_SECONDS: i64 = 90_000;

/// The bookings that share time with the range [?2, ?1): starting before its end and ending after its start. ?3 is
/// the range's start minus [`MAX_BOOKING_SECONDS`]: a booking that ends after the start began after ?3, and this
/// lower bound lets the start index skip the history before it instead of walking it.
const BOOKINGS_IN: &str = "SELECT id, studio_id, type_id, starts_at, ends_at,
        title, note, customer_name, customer_phone, customer_email, people
    FROM bookings
    WHERE starts_at < ?1 AND ends_at > ?2 AND starts_at > ?3
    ORDER BY starts_at, id";

/// A booking row as stored, before it is checked.
struct Stored {
    id: BookingId,
    studio: StudioId,
    kind: Option<BookingTypeId>,
    starts_at: i64,
    ends_at: i64,
    details: RawDetails,
}

impl Stored {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Stored> {
        let people: Option<i64> = row.get(10)?;
        Ok(Stored {
            id: BookingId(row.get(0)?),
            studio: StudioId(row.get(1)?),
            kind: row.get::<_, Option<_>>(2)?.map(BookingTypeId),
            starts_at: row.get(3)?,
            ends_at: row.get(4)?,
            details: RawDetails {
                title: row.get(5)?,
                note: row.get(6)?,
                customer_name: row.get(7)?,
                customer_phone: row.get(8)?,
                customer_email: row.get(9)?,
                people: people.map_or_default(|n| n.to_string()),
            },
        })
    }

    /// Checks the row like the app checks a new booking.
    fn booking(self) -> Result<Booking, StorageError> {
        let id = self.id;
        let invalid = |reason: String| StorageError::InvalidBooking { id, reason };
        let start = Timestamp::from_second(self.starts_at).map_err(|err| invalid(err.to_string()))?;
        let end = Timestamp::from_second(self.ends_at).map_err(|err| invalid(err.to_string()))?;
        let time = TimeRange::new(start, end).ok_or_else(|| invalid("the end is not after the start".to_owned()))?;
        // DetailErrors has no Display; its Debug names every field and what is wrong with it.
        let details = BookingDetails::parse(&self.details).map_err(|errors| invalid(format!("{errors:?}")))?;
        Ok(Booking {
            id,
            studio: self.studio,
            kind: self.kind,
            time,
            details,
        })
    }
}

/// Turns the number of rows a statement on one booking changed into [`StorageError::BookingNotFound`] if it was none.
fn found(changed: usize, id: BookingId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::BookingNotFound { id });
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

/// Fails if the studio or the type of `booking` is not stored. A clearer error than the foreign key's, which does
/// not say which reference failed.
fn ensure_references(conn: &Connection, booking: &NewBooking) -> Result<(), StorageError> {
    if !exists(conn, "studios", booking.studio.0)? {
        return Err(StorageError::StudioNotFound { id: booking.studio });
    }
    if let Some(kind) = booking.kind
        && !exists(conn, "booking_types", kind.0)?
    {
        return Err(StorageError::BookingTypeNotFound { id: kind });
    }
    Ok(())
}

impl Database {
    /// Every booking that shares time with `range` (bookings that only touch it are left out), earliest start first.
    /// The range is compared in whole seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidBooking`] if a stored booking breaks the booking rules.
    pub fn bookings_in(&self, range: &TimeRange) -> Result<Vec<Booking>, StorageError> {
        let mut stmt = self.conn.prepare(BOOKINGS_IN).map_err(query)?;
        let rows = stmt
            .query_map(
                [
                    range.end().as_second(),
                    range.start().as_second(),
                    range.start().as_second() - MAX_BOOKING_SECONDS,
                ],
                Stored::read,
            )
            .map_err(query)?;
        let mut bookings = Vec::new();
        for row in rows {
            bookings.push(row.map_err(query)?.booking()?);
        }
        Ok(bookings)
    }

    /// Stores a new booking under a new id. Its times are stored in whole seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`], [`StorageError::BookingTypeNotFound`] if its studio or type is not stored
    /// (nothing written), [`StorageError::Query`].
    pub fn add_booking(&self, booking: &NewBooking) -> Result<Booking, StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, booking)?;
        let id = BookingId::new();
        let details = &booking.details;
        tx.execute(
            "INSERT INTO bookings (id, studio_id, type_id, starts_at, ends_at,
                    title, note, customer_name, customer_phone, customer_email, people)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            rusqlite::params![
                id.0,
                booking.studio.0,
                booking.kind.map(|kind| kind.0),
                booking.time.start().as_second(),
                booking.time.end().as_second(),
                details.title(),
                details.note(),
                details.customer_name(),
                details.customer_phone(),
                details.customer_email(),
                details.people(),
            ],
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(Booking {
            id,
            studio: booking.studio,
            kind: booking.kind,
            time: booking.time,
            details: booking.details.clone(),
        })
    }

    /// Gives booking `id` every value of `booking`: studio, type, time and details. Its times are stored in whole
    /// seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::BookingNotFound`], [`StorageError::StudioNotFound`], [`StorageError::BookingTypeNotFound`]
    /// (nothing changed), [`StorageError::Query`].
    pub fn update_booking(&self, id: BookingId, booking: &NewBooking) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, booking)?;
        let details = &booking.details;
        let changed = tx
            .execute(
                "UPDATE bookings SET studio_id = ?2, type_id = ?3, starts_at = ?4, ends_at = ?5,
                title = ?6, note = ?7, customer_name = ?8, customer_phone = ?9, customer_email = ?10, people = ?11
             WHERE id = ?1",
                rusqlite::params![
                    id.0,
                    booking.studio.0,
                    booking.kind.map(|kind| kind.0),
                    booking.time.start().as_second(),
                    booking.time.end().as_second(),
                    details.title(),
                    details.note(),
                    details.customer_name(),
                    details.customer_phone(),
                    details.customer_email(),
                    details.people(),
                ],
            )
            .map_err(query)?;
        // Dropping the transaction rolls it back; it changed nothing anyway.
        found(changed, id)?;
        tx.commit().map_err(query)
    }

    /// Deletes booking `id`.
    ///
    /// # Errors
    /// [`StorageError::BookingNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_booking(&self, id: BookingId) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute("DELETE FROM bookings WHERE id = ?1", [id.0])
            .map_err(query)?;
        found(changed, id)
    }

    /// How many bookings studio `id` has; 0 for an unknown studio.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn booking_count_for_studio(&self, id: StudioId) -> Result<u64, StorageError> {
        self.count("SELECT count(*) FROM bookings WHERE studio_id = ?1", id.0)
    }

    /// How many bookings have type `id`; 0 for an unknown type.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn booking_count_for_type(&self, id: BookingTypeId) -> Result<u64, StorageError> {
        self.count("SELECT count(*) FROM bookings WHERE type_id = ?1", id.0)
    }

    /// The count a `SELECT count(*)` statement with one parameter returns.
    fn count(&self, sql: &str, param: impl ToSql) -> Result<u64, StorageError> {
        let count: i64 = self.conn.query_row(sql, [param], |row| row.get(0)).map_err(query)?;
        // count(*) is never negative.
        Ok(count.unsigned_abs())
    }
}

#[cfg(test)]
mod rebuild_tests;
#[cfg(test)]
mod tests;
