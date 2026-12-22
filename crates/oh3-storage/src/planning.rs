//! The `planning` table: the studio's planning settings every machine agrees on, in one row (ADR 0018).

use oh3_core::{BreakLength, PeopleWorking, Planning};
use rusqlite::OptionalExtension;

use crate::database::query;
use crate::{Database, StorageError};

impl Database {
    /// The planning settings: the number of people working and the break after an entry, read together.
    ///
    /// # Errors
    /// [`StorageError::PlanningMissing`] if the table has no row, [`StorageError::InvalidPeopleWorking`] if the stored
    /// number is not 1 to 9, [`StorageError::InvalidBreakLength`] if the stored break is not 5 to 60 minutes in steps
    /// of 5 (these three only for a file changed outside the app), [`StorageError::Query`].
    pub fn planning(&self) -> Result<Planning, StorageError> {
        let (people, minutes): (i64, i64) = self
            .conn
            .query_row(
                "SELECT people_working, break_minutes FROM planning WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(query)?
            .ok_or(StorageError::PlanningMissing)?;
        Ok(Planning {
            people: u8::try_from(people)
                .ok()
                .and_then(PeopleWorking::new)
                .ok_or(StorageError::InvalidPeopleWorking { stored: people })?,
            break_length: u8::try_from(minutes)
                .ok()
                .and_then(BreakLength::new)
                .ok_or(StorageError::InvalidBreakLength { stored: minutes })?,
            ..Planning::default()
        })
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

    /// Stores `length` as the break after an entry.
    ///
    /// # Errors
    /// [`StorageError::PlanningMissing`] if the table has no row (nothing written), [`StorageError::Query`].
    pub fn set_break_length(&self, length: BreakLength) -> Result<(), StorageError> {
        let changed = self
            .conn
            .execute(
                "UPDATE planning SET break_minutes = ?1 WHERE id = 1",
                [length.minutes()],
            )
            .map_err(query)?;
        if changed == 0 {
            return Err(StorageError::PlanningMissing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
