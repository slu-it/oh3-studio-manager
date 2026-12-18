//! The `planning` table: the studio's planning settings every machine agrees on, in one row (ADR 0018).

use oh3_core::PeopleWorking;
use rusqlite::OptionalExtension;

use crate::database::query;
use crate::{Database, StorageError};

impl Database {
    /// The number of people working.
    ///
    /// # Errors
    /// [`StorageError::PlanningMissing`] if the table has no row, [`StorageError::InvalidPeopleWorking`] if the stored
    /// number is not 1 to 9 (both only for a file changed outside the app), [`StorageError::Query`].
    pub fn people_working(&self) -> Result<PeopleWorking, StorageError> {
        let stored: i64 = self
            .conn
            .query_row("SELECT people_working FROM planning WHERE id = 1", [], |row| row.get(0))
            .optional()
            .map_err(query)?
            .ok_or(StorageError::PlanningMissing)?;
        u8::try_from(stored)
            .ok()
            .and_then(PeopleWorking::new)
            .ok_or(StorageError::InvalidPeopleWorking { stored })
    }

    /// Stores `people` as the number of people working.
    ///
    /// # Errors
    /// [`StorageError::PlanningMissing`] if the table has no row (nothing written), [`StorageError::Query`].
    pub fn set_people_working(&self, people: PeopleWorking) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute("UPDATE planning SET people_working = ?1 WHERE id = 1", [people.get()])
            .map_err(query)?;
        if changed == 0 {
            return Err(StorageError::PlanningMissing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
