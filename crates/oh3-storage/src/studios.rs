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
mod tests {
    use oh3_core::{MAX_NAME_CHARS, Studio, StudioId, StudioName};
    use rstest::rstest;

    use crate::{Database, StorageError};

    fn open(dir: &tempfile::TempDir) -> Database {
        Database::open_in(dir.path()).unwrap()
    }

    #[test]
    fn a_deleted_studios_id_is_not_given_to_the_next_one() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        db.add_studio(&StudioName::parse("A").unwrap()).unwrap();
        let b = db.add_studio(&StudioName::parse("B").unwrap()).unwrap();
        db.delete_studio(b.id).unwrap();

        let c = db.add_studio(&StudioName::parse("C").unwrap()).unwrap();

        assert_ne!(c.id, b.id);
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

    fn positions(db: &Database) -> Vec<i64> {
        let mut stmt = db
            .connection()
            .prepare("SELECT position FROM studios ORDER BY position")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn delete_removes_the_studio_and_keeps_the_others_in_order_with_contiguous_positions() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let (a, b, c, d) = (add(&db, "A"), add(&db, "B"), add(&db, "C"), add(&db, "D"));

        db.delete_studio(b.id).unwrap();

        assert_eq!(db.studios().unwrap(), [a, c, d]);
        assert_eq!(positions(&db), [0, 1, 2]);
    }

    #[test]
    fn a_studio_added_after_a_delete_comes_last() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));
        db.delete_studio(a.id).unwrap();

        let d = add(&db, "D");

        assert_eq!(db.studios().unwrap(), [b, c, d]);
    }

    #[test]
    fn deleting_an_unknown_studio_fails_and_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let a = add(&db, "A");
        let unknown = StudioId(a.id.0 + 1);

        let err = db.delete_studio(unknown).unwrap_err();

        assert!(
            matches!(err, StorageError::StudioNotFound { id } if id == unknown.0),
            "{err:?}"
        );
        assert_eq!(db.studios().unwrap(), [a]);
    }

    #[test]
    fn reorder_sets_the_given_order_with_contiguous_positions_and_it_survives_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));

        db.reorder_studios(&[c.id, a.id, b.id]).unwrap();
        drop(db);

        let db = open(&tmp);
        assert_eq!(db.studios().unwrap(), [c, a, b]);
        assert_eq!(positions(&db), [0, 1, 2]);
    }

    /// Stands for an id no stored studio has.
    const UNKNOWN: usize = usize::MAX;

    // Every non-empty case starts with a studio other than the first, so applying it partly would show in the stored
    // order; the empty case would write nothing anyway and checks only the error.
    #[rstest]
    #[case::missing(&[1, 0])]
    #[case::none(&[])]
    #[case::extra(&[2, 1, 0, UNKNOWN])]
    #[case::duplicate_instead_of_one(&[1, 1, 0])]
    #[case::duplicate_on_top(&[2, 1, 0, 2])]
    #[case::unknown_instead_of_one(&[2, UNKNOWN, 0])]
    fn reorder_not_listing_every_studio_once_fails_and_changes_nothing(#[case] indices: &[usize]) {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let added = vec![add(&db, "A"), add(&db, "B"), add(&db, "C")];
        let unknown = StudioId(added.iter().map(|s| s.id.0).max().unwrap() + 1);
        let order: Vec<StudioId> = indices
            .iter()
            .map(|&i| if i == UNKNOWN { unknown } else { added[i].id })
            .collect();

        let err = db.reorder_studios(&order).unwrap_err();

        assert!(matches!(err, StorageError::ReorderMismatch), "{err:?}");
        assert_eq!(db.studios().unwrap(), added);
    }

    #[test]
    fn two_studios_may_share_a_name() {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);

        let (first, second) = (add(&db, "Studio"), add(&db, "Studio"));

        assert_ne!(first.id, second.id);
        assert_eq!(db.studios().unwrap(), [first, second]);
    }
}
