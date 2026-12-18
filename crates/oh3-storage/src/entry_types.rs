//! The `entry_types` table: the kinds of entry (shooting, rental, …) in the order the user arranged them.

use oh3_core::{EntryType, EntryTypeId, TypeName, TypePattern};
use rusqlite::Connection;

use crate::database::{delete_ordered, query, reorder};
use crate::{Database, StorageError};

/// All entry types in the user's order, read on `conn` (the database or a transaction on it).
fn read_types(conn: &Connection) -> Result<Vec<EntryType>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT id, name, pattern FROM entry_types ORDER BY position, id")
        .map_err(query)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                EntryTypeId(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(query)?;
    let mut types = Vec::new();
    for row in rows {
        let (id, stored, key) = row.map_err(query)?;
        let name = TypeName::parse(&stored).map_err(|reason| StorageError::InvalidTypeName { id, reason })?;
        let pattern = TypePattern::from_key(&key).ok_or(StorageError::InvalidTypePattern { id, key })?;
        types.push(EntryType {
            id,
            name,
            pattern,
            needs_person: false,
        });
    }
    Ok(types)
}

/// Turns the number of rows a statement on one type changed into [`StorageError::EntryTypeNotFound`] if it was none.
fn found(changed: usize, id: EntryTypeId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::EntryTypeNotFound { id });
    }
    Ok(())
}

/// Fails with [`StorageError::DuplicateTypeName`] if a stored type other than `except` has `name`, ignoring case.
fn ensure_unique(conn: &Connection, name: &TypeName, except: Option<EntryTypeId>) -> Result<(), StorageError> {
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
    /// All entry types in the user's order.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidTypeName`] if a stored name breaks the name rule,
    /// [`StorageError::InvalidTypePattern`] if a stored pattern is no known key.
    pub fn entry_types(&self) -> Result<Vec<EntryType>, StorageError> {
        read_types(&self.conn)
    }

    /// Stores a new entry type with `pattern` after the last one, under a new id.
    ///
    /// # Errors
    /// [`StorageError::DuplicateTypeName`] if a stored type has the same name ignoring case (nothing written),
    /// [`StorageError::InvalidTypeName`], [`StorageError::InvalidTypePattern`] (both from the uniqueness check's read of
    /// the stored types), [`StorageError::Query`].
    pub fn add_entry_type(&self, name: &TypeName, pattern: TypePattern) -> Result<EntryType, StorageError> {
        let tx = self.write_transaction()?;
        ensure_unique(&tx, name, None)?;
        let id = EntryTypeId::new();
        tx.execute(
            "INSERT INTO entry_types (id, name, pattern, position)
             VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM entry_types))",
            (id.0, name.as_str(), pattern.key()),
        )
        .map_err(query)?;
        tx.commit().map_err(query)?;
        Ok(EntryType {
            id,
            name: name.clone(),
            pattern,
            needs_person: false,
        })
    }

    /// Gives entry type `id` a new name and pattern.
    ///
    /// # Errors
    /// [`StorageError::EntryTypeNotFound`], [`StorageError::DuplicateTypeName`] if another type has the name
    /// ignoring case (nothing changed in both cases), [`StorageError::InvalidTypeName`],
    /// [`StorageError::InvalidTypePattern`] (both from the uniqueness check's read of the stored types),
    /// [`StorageError::Query`].
    pub fn update_entry_type(
        &self,
        id: EntryTypeId,
        name: &TypeName,
        pattern: TypePattern,
    ) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        ensure_unique(&tx, name, Some(id))?;
        let changed = tx
            .execute(
                "UPDATE entry_types SET name = ?1, pattern = ?2 WHERE id = ?3",
                (name.as_str(), pattern.key(), id.0),
            )
            .map_err(query)?;
        // Dropping the transaction rolls it back; it changed nothing anyway.
        found(changed, id)?;
        tx.commit().map_err(query)
    }

    /// Deletes entry type `id`; its entries keep everything but their type. The types after it move up, so
    /// positions stay 0..n-1.
    ///
    /// # Errors
    /// [`StorageError::EntryTypeNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_entry_type(&self, id: EntryTypeId) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        // The reference has no ON DELETE action (see `MIGRATIONS`), so the entries are untyped first.
        tx.execute("UPDATE calendar_entries SET type_id = NULL WHERE type_id = ?1", [id.0])
            .map_err(query)?;
        // Dropping the transaction rolls it back, with the entries' update (which found none anyway).
        if !delete_ordered(&tx, "entry_types", id.0)? {
            return Err(StorageError::EntryTypeNotFound { id });
        }
        tx.commit().map_err(query)
    }

    /// Puts the entry types in exactly the order of `order`, in one transaction.
    ///
    /// # Errors
    /// [`StorageError::TypeReorderMismatch`] if `order` does not list every stored type exactly once (nothing
    /// changed), [`StorageError::Query`].
    pub fn reorder_entry_types(&self, order: &[EntryTypeId]) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let ids: Vec<_> = order.iter().map(|id| id.0).collect();
        // Dropping the transaction rolls it back; it changed nothing anyway.
        if !reorder(&tx, "entry_types", &ids)? {
            return Err(StorageError::TypeReorderMismatch);
        }
        tx.commit().map_err(query)
    }
}

#[cfg(test)]
mod tests;
