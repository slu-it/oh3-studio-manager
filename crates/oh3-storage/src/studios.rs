//! The `studios` table: the user's studios in the order the user arranged them.

use oh3_core::{Studio, StudioColor, StudioId, StudioName};

use crate::database::{delete_ordered, query, reorder};
use crate::{Database, StorageError};

/// Turns the number of rows a statement on one studio changed into [`StorageError::StudioNotFound`] if it was none.
fn found(changed: usize, id: StudioId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::StudioNotFound { id });
    }
    Ok(())
}

impl Database {
    /// All studios in the user's order.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidStudioName`] if a stored name breaks the name rule,
    /// [`StorageError::InvalidStudioColor`] if a stored colour is no known key.
    pub fn studios(&self) -> Result<Vec<Studio>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM studios ORDER BY position, id")
            .map_err(query)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    StudioId(row.get(0)?),
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(query)?;
        let mut studios = Vec::new();
        for row in rows {
            let (id, stored, key) = row.map_err(query)?;
            let name = StudioName::parse(&stored).map_err(|reason| StorageError::InvalidStudioName { id, reason })?;
            let color = StudioColor::from_key(&key).ok_or(StorageError::InvalidStudioColor { id, key })?;
            studios.push(Studio { id, name, color });
        }
        Ok(studios)
    }

    /// Stores a new studio after the last one, under a new id.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn add_studio(&self, name: &StudioName, color: StudioColor) -> Result<Studio, StorageError> {
        let id = StudioId::new();
        self.conn
            .execute(
                "INSERT INTO studios (id, name, color, position)
                 VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM studios))",
                (id.0, name.as_str(), color.key()),
            )
            .map_err(query)?;
        Ok(Studio {
            id,
            name: name.clone(),
            color,
        })
    }

    /// Gives studio `id` a new name and colour, in one statement.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn update_studio(&self, id: StudioId, name: &StudioName, color: StudioColor) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute(
                "UPDATE studios SET name = ?1, color = ?2 WHERE id = ?3",
                (name.as_str(), color.key(), id.0),
            )
            .map_err(query)?;
        found(changed, id)
    }

    /// Deletes studio `id` and all its entries; the studios after it move up, so positions stay 0..n-1.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_studio(&self, id: StudioId) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        // The reference has no ON DELETE action (see `MIGRATIONS`), so the entries go first.
        tx.execute("DELETE FROM calendar_entries WHERE studio_id = ?1", [id.0])
            .map_err(query)?;
        // Dropping the transaction rolls it back, with the entries' delete (which found none anyway).
        if !delete_ordered(&tx, "studios", id.0)? {
            return Err(StorageError::StudioNotFound { id });
        }
        tx.commit().map_err(query)
    }

    /// Puts the studios in exactly the order of `order`, in one transaction.
    ///
    /// # Errors
    /// [`StorageError::ReorderMismatch`] if `order` does not list every stored studio exactly once (nothing changed),
    /// [`StorageError::Query`].
    pub fn reorder_studios(&self, order: &[StudioId]) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let ids: Vec<_> = order.iter().map(|id| id.0).collect();
        // Dropping the transaction rolls it back; it changed nothing anyway.
        if !reorder(&tx, "studios", &ids)? {
            return Err(StorageError::ReorderMismatch);
        }
        tx.commit().map_err(query)
    }
}

#[cfg(test)]
mod tests;
