//! The `customers` table: everyone who books, the archived ones included (ADR 0014). Rows are never deleted.

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookingStatus, Customer, CustomerDetails, CustomerId, RawCustomer, day_range, email_owner, refused_for_deleted,
};
use rusqlite::Connection;

use crate::database::query;
use crate::{Database, StorageError};

/// What a customer still has from today on: what [`oh3_core::booking_upcoming_for`] and
/// [`oh3_core::entry_upcoming_for`] say is upcoming for them, counted in SQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Upcoming {
    /// Bookings of today or later, neither cancelled nor archived.
    pub bookings: u64,
    /// Standalone entries that end today or later.
    pub entries: u64,
}

/// All customers by id, read on `conn` (the database or a transaction on it).
fn read_customers(conn: &Connection) -> Result<Vec<Customer>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT id, name, email, phone, notes, archived_at IS NOT NULL FROM customers ORDER BY id")
        .map_err(query)?;
    let rows = stmt
        .query_map([], |row| {
            let raw = RawCustomer {
                name: row.get(1)?,
                email: row.get(2)?,
                phone: row.get(3)?,
                notes: row.get(4)?,
            };
            Ok((CustomerId(row.get(0)?), raw, row.get::<_, bool>(5)?))
        })
        .map_err(query)?;
    let mut customers = Vec::new();
    for row in rows {
        let (id, raw, archived) = row.map_err(query)?;
        // CustomerErrors has no Display; its Debug names every field and what is wrong with it.
        let details = CustomerDetails::parse(&raw).map_err(|errors| StorageError::InvalidCustomer {
            id,
            reason: format!("{errors:?}"),
        })?;
        customers.push(Customer { id, details, archived });
    }
    Ok(customers)
}

/// Fails with [`StorageError::DuplicateCustomerEmail`] if a customer other than `except` has the email of `details`
/// ([`email_owner`]).
fn ensure_email_free(
    conn: &Connection,
    details: &CustomerDetails,
    except: Option<CustomerId>,
) -> Result<(), StorageError> {
    if email_owner(details.email(), except, &read_customers(conn)?).is_some() {
        return Err(StorageError::DuplicateCustomerEmail {
            email: details.email().to_owned(),
        });
    }
    Ok(())
}

/// Fails with [`StorageError::CustomerNotFound`] if customer `id` is not stored or archived.
pub(crate) fn ensure_active(conn: &Connection, id: CustomerId) -> Result<(), StorageError> {
    let active: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM customers WHERE id = ?1 AND archived_at IS NULL)",
            [id.0],
            |row| row.get(0),
        )
        .map_err(query)?;
    if active {
        Ok(())
    } else {
        Err(StorageError::CustomerNotFound { id })
    }
}

/// Fails with [`StorageError::UpcomingForDeletedCustomer`] if a change would give a deleted customer something upcoming
/// ([`refused_for_deleted`]): `before` and `after` are the customers the changed booking or entry is upcoming for.
pub(crate) fn ensure_not_for_deleted(
    conn: &Connection,
    before: Option<CustomerId>,
    after: Option<CustomerId>,
) -> Result<(), StorageError> {
    let Some(id) = after else {
        return Ok(());
    };
    let deleted = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM customers WHERE id = ?1 AND archived_at IS NOT NULL)",
            [id.0],
            |row| row.get(0),
        )
        .map_err(query)?;
    if refused_for_deleted(before, after, deleted) {
        return Err(StorageError::UpcomingForDeletedCustomer { id });
    }
    Ok(())
}

/// What [`Database::customer_upcoming`] returns, read on `conn` (the database or a transaction on it).
fn upcoming(conn: &Connection, id: CustomerId, today: Date) -> Result<Upcoming, StorageError> {
    let bookings: i64 = conn
        .query_row(
            "SELECT count(*) FROM bookings
                WHERE customer_id = ?1 AND day >= ?2 AND status <> ?3 AND archived_at IS NULL",
            (id.0, today.to_string(), BookingStatus::Cancelled.key()),
            |row| row.get(0),
        )
        .map_err(query)?;
    let entries: i64 = conn
        .query_row(
            "SELECT count(*) FROM calendar_entries WHERE customer_id = ?1 AND ends_at > ?2",
            (id.0, day_range(today).start().as_second()),
            |row| row.get(0),
        )
        .map_err(query)?;
    // count(*) is never negative.
    Ok(Upcoming {
        bookings: bookings.unsigned_abs(),
        entries: entries.unsigned_abs(),
    })
}

impl Database {
    /// All customers, archived ones included and flagged, in the order of their ids (roughly the order they were
    /// added).
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidCustomer`] if a stored customer breaks the customer rules.
    pub fn customers(&self) -> Result<Vec<Customer>, StorageError> {
        read_customers(&self.conn)
    }

    /// Stores a new customer under a new id.
    ///
    /// # Errors
    /// [`StorageError::DuplicateCustomerEmail`] if a customer who is not archived has the same email ignoring case
    /// (nothing written), [`StorageError::InvalidCustomer`], [`StorageError::Query`].
    pub fn add_customer(&self, details: &CustomerDetails) -> Result<Customer, StorageError> {
        let tx = self.write_transaction()?;
        ensure_email_free(&tx, details, None)?;
        let id = CustomerId::new();
        tx.execute(
            "INSERT INTO customers (id, name, email, phone, notes) VALUES (?1, ?2, ?3, ?4, ?5)",
            (id.0, details.name(), details.email(), details.phone(), details.notes()),
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(Customer {
            id,
            details: details.clone(),
            archived: false,
        })
    }

    /// Gives customer `id` every value of `details`.
    ///
    /// # Errors
    /// [`StorageError::CustomerNotFound`] if there is none or it is archived, [`StorageError::DuplicateCustomerEmail`]
    /// if another customer who is not archived has the email ignoring case (nothing changed in both cases),
    /// [`StorageError::InvalidCustomer`], [`StorageError::Query`].
    pub fn update_customer(&self, id: CustomerId, details: &CustomerDetails) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_active(&tx, id)?;
        ensure_email_free(&tx, details, Some(id))?;
        tx.execute(
            "UPDATE customers SET name = ?2, email = ?3, phone = ?4, notes = ?5 WHERE id = ?1",
            (id.0, details.name(), details.email(), details.phone(), details.notes()),
        )
        .map_err(query)?;
        tx.commit().map_err(query)
    }

    /// What keeps customer `id` from being archived on `today` (the Berlin date); nothing for an unknown customer.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn customer_upcoming(&self, id: CustomerId, today: Date) -> Result<Upcoming, StorageError> {
        upcoming(&self.conn, id, today)
    }

    /// Archives customer `id` as of `now`: the row stays, for the bookings and entries that name it.
    ///
    /// # Errors
    /// [`StorageError::CustomerNotFound`] if there is none or it is archived already,
    /// [`StorageError::CustomerHasUpcoming`] if it has bookings or entries from `today` (the Berlin date) on (nothing
    /// changed in both cases), [`StorageError::Query`].
    pub fn archive_customer(&self, id: CustomerId, today: Date, now: Timestamp) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_active(&tx, id)?;
        let Upcoming { bookings, entries } = upcoming(&tx, id, today)?;
        if bookings > 0 || entries > 0 {
            return Err(StorageError::CustomerHasUpcoming { bookings, entries });
        }
        tx.execute(
            "UPDATE customers SET archived_at = ?2 WHERE id = ?1",
            (id.0, now.as_second()),
        )
        .map_err(query)?;
        tx.commit().map_err(query)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod upcoming_tests;
