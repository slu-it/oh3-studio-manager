//! The rebuild rule of `MIGRATIONS`, proven on the tables that bookings reference: a future migration that rebuilds
//! `studios` or `booking_types` keeps the bookings, and the ways that break them fail and roll back.

use oh3_core::{Booking, SEED_BOOKING_TYPES};
use rstest::rstest;

use super::tests::{add_studio, everything, new_booking, open, ten_to_eleven};
use crate::migrations::{MIGRATIONS, migrate};
use crate::{Database, StorageError};

// A future migration that rebuilds a referenced table follows the rule in `MIGRATIONS`: defer the foreign keys, copy
// the rows out, drop the table, create it again under its own name, copy the rows back, drop the copy. These
// constants are the steps after the first.

/// A future rebuild of `studios` that allows one more colour (ADR 0012), without the rule's first statement.
const REBUILD_STUDIOS: &str = "
    CREATE TABLE studios_copy AS SELECT id, name, position, color FROM studios;
    DROP TABLE studios;
    CREATE TABLE studios (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100 AND instr(name, char(0)) = 0),
        position INTEGER NOT NULL,
        color TEXT NOT NULL DEFAULT 'blue'
            CHECK (color IN ('red','orange','yellow','green','teal','blue','purple','pink','grey'))
    ) WITHOUT ROWID;
    INSERT INTO studios (id, name, position, color) SELECT id, name, position, color FROM studios_copy;
    DROP TABLE studios_copy;";

/// A future rebuild of `booking_types` that allows longer names, without the rule's first statement.
const REBUILD_TYPES: &str = "
    CREATE TABLE booking_types_copy AS SELECT id, name, striped, position FROM booking_types;
    DROP TABLE booking_types;
    CREATE TABLE booking_types (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80 AND instr(name, char(0)) = 0),
        striped INTEGER NOT NULL DEFAULT 0 CHECK (striped IN (0, 1)),
        position INTEGER NOT NULL
    ) WITHOUT ROWID;
    INSERT INTO booking_types (id, name, striped, position)
        SELECT id, name, striped, position FROM booking_types_copy;
    DROP TABLE booking_types_copy;";

/// The rule's first statement for a rebuild migration (see `MIGRATIONS`).
const DEFER: &str = "PRAGMA defer_foreign_keys = ON;";

/// A database at the current version with a studio and a booking of a seed type.
fn database_with_a_typed_booking(tmp: &tempfile::TempDir) -> (Database, Booking) {
    let db = open(tmp);
    let studio = add_studio(&db, "A");
    let booking = db
        .add_booking(&new_booking(studio, Some(SEED_BOOKING_TYPES[4].0), ten_to_eleven()))
        .unwrap();
    (db, booking)
}

/// Runs `MIGRATIONS` plus `extra` on the open connection (foreign keys on, as when the app opens the file).
fn migrate_with(db: &mut Database, extra: &[String]) -> Result<(), StorageError> {
    let path = db.path().to_path_buf();
    let all: Vec<&str> = MIGRATIONS
        .iter()
        .copied()
        .chain(extra.iter().map(String::as_str))
        .collect();
    migrate(&mut db.conn, &path, &all)
}

// Dropping a table deletes its rows first while foreign keys are on, and counts every booking that loses its studio
// or type as a violation. Deferred, the count is checked at the commit; inserting the rows back into the table of the
// same name counts them down again.
// The pragma lasts until the commit, so in the case with both rebuilds the second one's own pragma changes nothing;
// the single cases show that each rebuild works with its own.
#[rstest]
#[case::studios(&[REBUILD_STUDIOS])]
#[case::types(&[REBUILD_TYPES])]
#[case::both(&[REBUILD_STUDIOS, REBUILD_TYPES])]
fn rebuilding_a_referenced_table_with_deferred_foreign_keys_keeps_the_bookings(#[case] rebuilds: &[&str]) {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, booking) = database_with_a_typed_booking(&tmp);
    let studios = db.studios().unwrap();
    let types = db.booking_types().unwrap();
    let migrations: Vec<String> = rebuilds.iter().map(|rebuild| format!("{DEFER}{rebuild}")).collect();

    let result = migrate_with(&mut db, &migrations);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(db.bookings_in(&everything()).unwrap(), [booking]);
    assert_eq!(db.studios().unwrap(), studios);
    assert_eq!(db.booking_types().unwrap(), types);
    let violations: i64 = db
        .connection()
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(violations, 0);
}

// Without the pragma the drop's implicit delete breaks the bookings' references at once, and the run rolls back.
#[rstest]
#[case::studios(REBUILD_STUDIOS)]
#[case::types(REBUILD_TYPES)]
fn rebuilding_a_referenced_table_without_deferred_foreign_keys_fails_and_keeps_everything(#[case] rebuild: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, booking) = database_with_a_typed_booking(&tmp);

    let result = migrate_with(&mut db, &[rebuild.to_owned()]);

    let next = MIGRATIONS.len() + 1;
    assert!(
        matches!(&result, Err(StorageError::Migrate { version, source, .. })
            if *version as usize == next && source.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
    assert_eq!(db.bookings_in(&everything()).unwrap(), [booking]);
}

// The rule's safety net: a rebuild that loses a row a booking references still fails, at the commit, and the whole run
// rolls back.
#[test]
fn a_deferred_rebuild_that_loses_a_referenced_row_fails_and_keeps_everything() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, booking) = database_with_a_typed_booking(&tmp);
    let losing = REBUILD_STUDIOS.replace("FROM studios_copy;", "FROM studios_copy WHERE 0;");

    let result = migrate_with(&mut db, &[format!("{DEFER}{losing}")]);

    assert!(
        matches!(&result, Err(StorageError::Migrate { source, .. })
            if source.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
    assert_eq!(db.bookings_in(&everything()).unwrap(), [booking]);
}

// Measured with SQLite 3.55.0: renaming a new table onto the referenced name does not count the violations of the
// drop down again, so this common recipe fails at the commit even with the pragma. The rule forbids it.
#[test]
fn renaming_a_new_table_onto_a_referenced_name_fails_even_with_deferred_foreign_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, booking) = database_with_a_typed_booking(&tmp);
    let rename = "CREATE TABLE studios_new (
            id BLOB PRIMARY KEY NOT NULL, name TEXT NOT NULL, position INTEGER NOT NULL, color TEXT NOT NULL
        ) WITHOUT ROWID;
        INSERT INTO studios_new (id, name, position, color) SELECT id, name, position, color FROM studios;
        DROP TABLE studios;
        ALTER TABLE studios_new RENAME TO studios;";

    let result = migrate_with(&mut db, &[format!("{DEFER}{rename}")]);

    assert!(
        matches!(&result, Err(StorageError::Migrate { source, .. })
            if source.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
    assert_eq!(db.bookings_in(&everything()).unwrap(), [booking]);
}
