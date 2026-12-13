//! The `bookings` table: every booking of every studio, with its time, type and details.

use jiff::Timestamp;
use oh3_core::{Booking, BookingDetails, BookingId, BookingTypeId, NewBooking, RawDetails, StudioId, TimeRange};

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
        let id = BookingId::new();
        let details = &booking.details;
        self.conn
            .execute(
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
        Ok(Booking {
            id,
            studio: booking.studio,
            kind: booking.kind,
            time: booking.time,
            details: booking.details.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
