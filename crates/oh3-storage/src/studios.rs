//! The `studios` table: the user's studios in the order the user arranged them.

use oh3_core::{Studio, StudioId, StudioName};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};

use crate::{Database, StorageError};

/// Wraps a failed statement.
fn query(source: rusqlite::Error) -> StorageError {
    StorageError::Query { source }
}

/// Turns the number of rows a statement on one studio changed into [`StorageError::StudioNotFound`] if it was none.
fn found(changed: usize, id: StudioId) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::StudioNotFound { id: id.0 });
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
    /// [`StorageError::Query`]; [`StorageError::InvalidStudioName`] if a stored name breaks the name rule.
    pub fn studios(&self) -> Result<Vec<Studio>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM studios ORDER BY position, id")
            .map_err(query)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
            .map_err(query)?;
        let mut studios = Vec::new();
        for row in rows {
            let (id, stored) = row.map_err(query)?;
            let name = StudioName::parse(&stored).map_err(|reason| StorageError::InvalidStudioName { id, reason })?;
            studios.push(Studio { id: StudioId(id), name });
        }
        Ok(studios)
    }

    /// Stores a new studio after the last one.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn add_studio(&self, name: &StudioName) -> Result<Studio, StorageError> {
        self.conn
            .execute(
                "INSERT INTO studios (name, position)
                 VALUES (?1, (SELECT coalesce(max(position) + 1, 0) FROM studios))",
                [name.as_str()],
            )
            .map_err(query)?;
        Ok(Studio {
            id: StudioId(self.conn.last_insert_rowid()),
            name: name.clone(),
        })
    }

    /// Gives studio `id` a new name.
    ///
    /// # Errors
    /// [`StorageError::StudioNotFound`] (nothing changed), [`StorageError::Query`].
    pub fn rename_studio(&self, id: StudioId, name: &StudioName) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute("UPDATE studios SET name = ?1 WHERE id = ?2", (name.as_str(), id.0))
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
            return Err(StorageError::StudioNotFound { id: id.0 });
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
            let mut stored: Vec<i64> = tx
                .prepare("SELECT id FROM studios")
                .map_err(query)?
                .query_map([], |row| row.get(0))
                .map_err(query)?
                .collect::<Result<_, _>>()
                .map_err(query)?;
            let mut given: Vec<i64> = order.iter().map(|id| id.0).collect();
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
