//! The `studios` table: the user's studios in the order the user arranged them.

use oh3_core::{Studio, StudioColor, StudioId, StudioName};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};

use crate::{Database, StorageError};

/// Wraps a failed statement.
fn query(source: rusqlite::Error) -> StorageError {
    StorageError::Query { source }
}

/// Turns the number of rows a statement on one studio changed into [`StorageError::StudioNotFound`] if it was none.
fn found(changed: usize, id: StudioId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::StudioNotFound { id });
    }
    Ok(())
}

impl Database {
    /// Starts a transaction that takes the write lock at once (`IMMEDIATE`): no other connection (a second app
    /// instance) can write between the transaction's reads and its writes, and there is no later read→write lock
    /// upgrade, which under WAL fails with `SQLITE_BUSY` at once instead of waiting for the busy timeout.
    ///
    /// `&self` suffices: the methods of this module never nest transactions, which is what the borrow checker would
    /// otherwise prove.
    fn write_transaction(&self) -> Result<Transaction<'_>, StorageError> {
        Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate).map_err(query)
    }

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

    /// Deletes studio `id`; the studios after it move up, so positions stay 0..n-1.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn delete_studio(&self, id: StudioId) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        let position: Option<i64> = tx
            .query_row("DELETE FROM studios WHERE id = ?1 RETURNING position", [id.0], |row| {
                row.get(0)
            })
            .optional()
            .map_err(query)?;
        // Dropping the transaction rolls it back; it changed nothing anyway.
        let Some(position) = position else {
            return Err(StorageError::StudioNotFound { id });
        };
        tx.execute(
            "UPDATE studios SET position = position - 1 WHERE position > ?1",
            [position],
        )
        .map_err(query)?;
        tx.commit().map_err(query)
    }

    /// Puts the studios in exactly the order of `order`, in one transaction.
    ///
    /// # Errors
    /// [`StorageError::ReorderMismatch`] if `order` does not list every stored studio exactly once (nothing changed),
    /// [`StorageError::Query`].
    pub fn reorder_studios(&self, order: &[StudioId]) -> Result<(), StorageError> {
        let tx = self.write_transaction()?;
        {
            let mut stored: Vec<StudioId> = tx
                .prepare("SELECT id FROM studios")
                .map_err(query)?
                .query_map([], |row| row.get(0).map(StudioId))
                .map_err(query)?
                .collect::<Result<_, _>>()
                .map_err(query)?;
            let mut given = order.to_vec();
            stored.sort_unstable();
            given.sort_unstable();
            // Equal sorted lists: every stored id exactly once, nothing else. Dropping the transaction rolls it back.
            if stored != given {
                return Err(StorageError::ReorderMismatch);
            }
            // No UNIQUE index on position, so positions may collide while this loop runs.
            let mut update = tx
                .prepare("UPDATE studios SET position = ?1 WHERE id = ?2")
                .map_err(query)?;
            for (position, id) in (0_i64..).zip(order) {
                update.execute((position, id.0)).map_err(query)?;
            }
        }
        tx.commit().map_err(query)
    }
}

#[cfg(test)]
mod tests;
