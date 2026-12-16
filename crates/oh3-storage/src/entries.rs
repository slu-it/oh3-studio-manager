//! The `calendar_entries` table: every entry of every studio, with its time, type, details, and who it is for.

use jiff::Timestamp;
use oh3_core::{
    BookingId, CalendarEntry, CustomerId, EntryDetails, EntryId, EntryLink, EntryTypeId, NewEntry, RawDetails,
    StudioId, TimeRange,
};
use rusqlite::{Connection, ToSql};

use crate::database::query;
use crate::{Database, StorageError};

/// The longest an entry can last, in seconds: it lies within one Berlin day (ADR 0013), and the fall-back day has
/// 25 hours. The table's CHECK (`ends_at - starts_at <= 90000`) holds every stored entry to it.
const MAX_ENTRY_SECONDS: i64 = 90_000;

/// The entries that share time with the range [?2, ?1): starting before its end and ending after its start. ?3 is
/// the range's start minus [`MAX_ENTRY_SECONDS`]: an entry that ends after the start began after ?3, and this
/// lower bound lets the start index skip the history before it instead of walking it.
const ENTRIES_IN: &str = "SELECT id, studio_id, type_id, starts_at, ends_at, title, note, customer_id, booking_id
    FROM calendar_entries
    WHERE starts_at < ?1 AND ends_at > ?2 AND starts_at > ?3
    ORDER BY starts_at, id";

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
        let start = Timestamp::from_second(self.starts_at).map_err(|err| invalid(err.to_string()))?;
        let end = Timestamp::from_second(self.ends_at).map_err(|err| invalid(err.to_string()))?;
        let time = TimeRange::new(start, end).ok_or_else(|| invalid("the end is not after the start".to_owned()))?;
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

impl Database {
    /// Every entry that shares time with `range` (entries that only touch it are left out), earliest start first.
    /// The range is compared in whole seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidEntry`] if a stored entry breaks the entry rules.
    pub fn entries_in(&self, range: &TimeRange) -> Result<Vec<CalendarEntry>, StorageError> {
        let mut stmt = self.conn.prepare(ENTRIES_IN).map_err(query)?;
        let rows = stmt
            .query_map(
                [
                    range.end().as_second(),
                    range.start().as_second(),
                    range.start().as_second() - MAX_ENTRY_SECONDS,
                ],
                Stored::read,
            )
            .map_err(query)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.map_err(query)?.entry()?);
        }
        Ok(entries)
    }

    /// Stores a new entry under a new id. Its times are stored in whole seconds; a fraction is truncated.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`], [`StorageError::EntryTypeNotFound`] if its studio or type is not stored
    /// (nothing written), [`StorageError::Query`].
    pub fn add_entry(&self, entry: &NewEntry) -> Result<CalendarEntry, StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, entry)?;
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
    /// [`StorageError::EntryNotFound`], [`StorageError::StudioNotFound`], [`StorageError::EntryTypeNotFound`]
    /// (nothing changed), [`StorageError::Query`].
    pub fn update_entry(&self, id: EntryId, entry: &NewEntry) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_references(&tx, entry)?;
        let details = &entry.details;
        let (customer, booking) = link_columns(entry.link);
        let changed = tx
            .execute(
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
        // Dropping the transaction rolls it back; it changed nothing anyway.
        found(changed, id)?;
        tx.commit().map_err(query)
    }

    /// Deletes entry `id`.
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
