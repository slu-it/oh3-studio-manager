//! The `booking_types` table: the kinds of booking (shooting, rental, …) in the order the user arranged them.

use oh3_core::{BookingType, BookingTypeId, TypeName};
use rusqlite::Connection;

use crate::database::{delete_ordered, query, reorder};
use crate::{Database, StorageError};

/// All booking types in the user's order, read on `conn` (the database or a transaction on it).
fn read_types(conn: &Connection) -> Result<Vec<BookingType>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT id, name, striped FROM booking_types ORDER BY position, id")
        .map_err(query)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                BookingTypeId(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })
        .map_err(query)?;
    let mut types = Vec::new();
    for row in rows {
        let (id, stored, striped) = row.map_err(query)?;
        let name = TypeName::parse(&stored).map_err(|reason| StorageError::InvalidTypeName { id, reason })?;
        types.push(BookingType { id, name, striped });
    }
    Ok(types)
}

/// Turns the number of rows a statement on one type changed into [`StorageError::BookingTypeNotFound`] if it was none.
fn found(changed: usize, id: BookingTypeId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::BookingTypeNotFound { id });
    }
    Ok(())
}

/// Fails with [`StorageError::DuplicateTypeName`] if a stored type other than `except` has `name`, ignoring case.
fn ensure_unique(conn: &Connection, name: &TypeName, except: Option<BookingTypeId>) -> Result<(), StorageError> {
    let taken = read_types(conn)?
        .iter()
        .any(|stored| Some(stored.id) != except && stored.name.same_as(name));
    if taken {
        return Err(StorageError::DuplicateTypeName {
            name: name.as_str().to_owned(),
        });
    }
    Ok(())
}

impl Database {
    /// All booking types in the user's order.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidTypeName`] if a stored name breaks the name rule.
    pub fn booking_types(&self) -> Result<Vec<BookingType>, StorageError> {
        read_types(&self.conn)
    }

    /// Stores a new booking type after the last one, under a new id.
    ///
    /// # Errors
    /// [`StorageError::DuplicateTypeName`] if a stored type has the same name ignoring case (nothing written),
    /// [`StorageError::InvalidTypeName`], [`StorageError::Query`].
    pub fn add_booking_type(&self, name: &TypeName, striped: bool) -> Result<BookingType, StorageError> {
        let tx = self.write_transaction()?;
        ensure_unique(&tx, name, None)?;
        let id = BookingTypeId::new();
        tx.execute(
            "INSERT INTO booking_types (id, name, striped, position)
             VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM booking_types))",
            (id.0, name.as_str(), striped),
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(BookingType {
            id,
            name: name.clone(),
            striped,
        })
    }

    /// Gives booking type `id` a new name and striping.
    ///
    /// # Errors
    /// [`StorageError::BookingTypeNotFound`], [`StorageError::DuplicateTypeName`] if another type has the name
    /// ignoring case (nothing changed in both cases), [`StorageError::InvalidTypeName`], [`StorageError::Query`].
    pub fn update_booking_type(&self, id: BookingTypeId, name: &TypeName, striped: bool) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_unique(&tx, name, Some(id))?;
        let changed = tx
            .execute(
                "UPDATE booking_types SET name = ?1, striped = ?2 WHERE id = ?3",
                (name.as_str(), striped, id.0),
            )
            .map_err(query)?;
        // Dropping the transaction rolls it back; it changed nothing anyway.
        found(changed, id)?;
        tx.commit().map_err(query)
    }

    /// Deletes booking type `id`; its bookings keep everything but their type. The types after it move up, so
    /// positions stay 0..n-1.
    ///
    /// # Errors
    /// [`StorageError::BookingTypeNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_booking_type(&self, id: BookingTypeId) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        // The reference has no ON DELETE action (see `MIGRATIONS`), so the bookings are untyped first.
        tx.execute("UPDATE bookings SET type_id = NULL WHERE type_id = ?1", [id.0])
            .map_err(query)?;
        // Dropping the transaction rolls it back, with the bookings' update (which found none anyway).
        if !delete_ordered(&tx, "booking_types", id.0)? {
            return Err(StorageError::BookingTypeNotFound { id });
        }
        tx.commit().map_err(query)
    }

    /// Puts the booking types in exactly the order of `order`, in one transaction.
    ///
    /// # Errors
    /// [`StorageError::TypeReorderMismatch`] if `order` does not list every stored type exactly once (nothing
    /// changed), [`StorageError::Query`].
    pub fn reorder_booking_types(&self, order: &[BookingTypeId]) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let ids: Vec<_> = order.iter().map(|id| id.0).collect();
        // Dropping the transaction rolls it back; it changed nothing anyway.
        if !reorder(&tx, "booking_types", &ids)? {
            return Err(StorageError::TypeReorderMismatch);
        }
        tx.commit().map_err(query)
    }
}

#[cfg(test)]
mod tests;
