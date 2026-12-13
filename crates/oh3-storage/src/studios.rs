//! The `studios` table: the user's studios in the order the user arranged them.

use oh3_core::{Studio, StudioId, StudioName};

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
}

#[cfg(test)]
mod tests {
    use oh3_core::{MAX_NAME_CHARS, Studio, StudioId, StudioName};
    use rstest::rstest;

    use crate::{Database, StorageError};

    fn open(dir: &tempfile::TempDir) -> Database {
        Database::open_in(dir.path()).unwrap()
    }

    #[test]
    fn opening_a_new_database_creates_the_studios_table() {
        let tmp = tempfile::tempdir().unwrap();

        let db = open(&tmp);

        let tables: i64 = db
            .connection()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'studios'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 1);
    }

    fn insert_raw(db: &Database, name: &str) -> rusqlite::Result<usize> {
        db.connection()
            .execute("INSERT INTO studios (name, position) VALUES (?1, 0)", [name])
    }

    #[rstest]
    #[case::ascii("a".repeat(MAX_NAME_CHARS + 1))]
    #[case::empty(String::new())]
    // SQLite's length() stops counting at a NUL: without its own check, both would pass the length check.
    #[case::nul_inside("a\0b".to_owned())]
    #[case::nul_before_too_many_chars(format!("x\0{}", "a".repeat(2 * MAX_NAME_CHARS)))]
    fn the_table_refuses_names_outside_the_rule(#[case] name: String) {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);

        let err = insert_raw(&db, &name).unwrap_err();

        assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    }

    // SQLite's length() counts characters of TEXT, like chars().count(): 100 two-byte chars are 200 bytes.
    #[test]
    fn the_table_accepts_the_longest_name_counted_in_chars() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);

        assert_eq!(insert_raw(&db, &"ä".repeat(MAX_NAME_CHARS)).unwrap(), 1);
    }

    fn name(text: &str) -> StudioName {
        StudioName::parse(text).unwrap()
    }

    fn add(db: &Database, text: &str) -> Studio {
        db.add_studio(&name(text)).unwrap()
    }

    #[test]
    fn a_new_database_has_no_studios() {
        let tmp = tempfile::tempdir().unwrap();

        assert_eq!(open(&tmp).studios().unwrap(), []);
    }

    #[test]
    fn added_studios_are_listed_in_the_order_they_were_added() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);

        let added = vec![add(&db, "Studio A"), add(&db, "Studio B"), add(&db, "Studio C")];

        assert_eq!(
            added.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["Studio A", "Studio B", "Studio C"]
        );
        assert_eq!(db.studios().unwrap(), added);
    }

    #[test]
    fn an_invalid_stored_name_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        db.connection()
            .execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        insert_raw(&db, "").unwrap();

        let err = db.studios().unwrap_err();

        assert!(
            matches!(
                err,
                StorageError::InvalidStudioName {
                    reason: oh3_core::NameError::Empty,
                    ..
                }
            ),
            "{err:?}"
        );
        assert!(err.to_string().ends_with(": the name is empty"), "{err}");
    }

    // A pasted NUL becomes a space in StudioName, so the name passes the table's NUL check.
    #[test]
    fn a_name_typed_with_a_nul_can_be_added() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);

        let added = db.add_studio(&name("\0x")).unwrap();

        assert_eq!(db.studios().unwrap(), [added]);
    }

    #[test]
    fn rename_changes_only_that_studio() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));

        db.rename_studio(b.id, &name("Studio B")).unwrap();

        let renamed = Studio {
            id: b.id,
            name: name("Studio B"),
        };
        assert_eq!(db.studios().unwrap(), [a, renamed, c]);
    }

    #[test]
    fn renaming_an_unknown_studio_fails_and_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let a = add(&db, "A");
        let unknown = StudioId(a.id.0 + 1);

        let err = db.rename_studio(unknown, &name("X")).unwrap_err();

        assert!(
            matches!(err, StorageError::StudioNotFound { id } if id == unknown.0),
            "{err:?}"
        );
        assert_eq!(db.studios().unwrap(), [a]);
    }
}
