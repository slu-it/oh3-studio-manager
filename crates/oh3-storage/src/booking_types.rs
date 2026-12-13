//! The `booking_types` table: the kinds of booking (shooting, rental, …) in the order the user arranged them.

use oh3_core::{BookingType, BookingTypeId, TypeName};

use crate::database::query;
use crate::{Database, StorageError};

impl Database {
    /// All booking types in the user's order.
    ///
    /// # Errors
    /// [`StorageError::Query`]; [`StorageError::InvalidTypeName`] if a stored name breaks the name rule.
    pub fn booking_types(&self) -> Result<Vec<BookingType>, StorageError> {
        let mut stmt = self
            .conn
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
}

#[cfg(test)]
mod tests;
