//! The rebuild rule of `MIGRATIONS`, proven on tables that entries and bookings reference: a future migration that
//! rebuilds `studios`, `entry_types`, `customers` or `bookings` keeps them, and the ways that break them fail and roll
//! back.

use oh3_core::{CalendarEntry, EntryLink, NewEntry, SEED_ENTRY_TYPES};
use rstest::rstest;

use crate::migrations::{MIGRATIONS, migrate};
use crate::test_support::{TODAY, add_booking, add_customer, add_studio, everything, new_entry, open, ten_to_eleven};
use crate::{Database, StorageError};

// A future migration that rebuilds a referenced table follows the rule in `MIGRATIONS`: defer the foreign keys, copy
// the rows out, drop the table, create it again under its own name, copy the rows back, create its indexes again, drop
// the copy. These constants are the steps after the first; only `bookings` has indexes.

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

/// A future rebuild of `entry_types` that allows longer names, without the rule's first statement.
const REBUILD_TYPES: &str = "
    CREATE TABLE entry_types_copy AS SELECT id, name, position, pattern, staffing FROM entry_types;
    DROP TABLE entry_types;
    CREATE TABLE entry_types (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80 AND instr(name, char(0)) = 0),
        position INTEGER NOT NULL,
        pattern TEXT NOT NULL DEFAULT 'plain'
            CHECK (pattern IN ('plain', 'stripes', 'reverse_stripes', 'dots', 'wide_stripes')),
        staffing TEXT NOT NULL DEFAULT 'free' CHECK (staffing IN ('binds', 'free', 'marker'))
    ) WITHOUT ROWID;
    INSERT INTO entry_types (id, name, position, pattern, staffing)
        SELECT id, name, position, pattern, staffing FROM entry_types_copy;
    DROP TABLE entry_types_copy;";

/// A future rebuild of `customers` that allows longer names, without the rule's first statement.
const REBUILD_CUSTOMERS: &str = "
    CREATE TABLE customers_copy AS SELECT id, name, email, phone, notes, archived_at FROM customers;
    DROP TABLE customers;
    CREATE TABLE customers (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 150 AND instr(name, char(0)) = 0),
        email TEXT NOT NULL DEFAULT '',
        phone TEXT NOT NULL DEFAULT '',
        notes TEXT NOT NULL DEFAULT '',
        archived_at INTEGER CHECK (archived_at IS NULL OR typeof(archived_at) = 'integer')
    ) WITHOUT ROWID;
    INSERT INTO customers (id, name, email, phone, notes, archived_at)
        SELECT id, name, email, phone, notes, archived_at FROM customers_copy;
    DROP TABLE customers_copy;";

/// A future rebuild of `bookings` that allows one more status (ADR 0014), without the rule's first statement.
const REBUILD_BOOKINGS: &str = "
    CREATE TABLE bookings_copy AS
        SELECT id, customer_id, day, people, title, note, status, archived_at, paid FROM bookings;
    DROP TABLE bookings;
    CREATE TABLE bookings (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        customer_id BLOB NOT NULL REFERENCES customers (id),
        day TEXT NOT NULL CHECK (date(day) IS day),
        people INTEGER CHECK (people IS NULL OR (typeof(people) = 'integer' AND people BETWEEN 1 AND 999)),
        title TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL CHECK (status IN ('requested','confirmed','editing','done','cancelled','invoiced')),
        archived_at INTEGER CHECK (archived_at IS NULL OR typeof(archived_at) = 'integer'),
        paid INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0, 1))
    ) WITHOUT ROWID;
    INSERT INTO bookings (id, customer_id, day, people, title, note, status, archived_at, paid)
        SELECT id, customer_id, day, people, title, note, status, archived_at, paid FROM bookings_copy;
    CREATE INDEX bookings_by_customer ON bookings (customer_id);
    CREATE INDEX bookings_by_day ON bookings (day);
    DROP TABLE bookings_copy;";

/// The rule's first statement for a rebuild migration (see `MIGRATIONS`).
const DEFER: &str = "PRAGMA defer_foreign_keys = ON;";

/// A database at the current version with a studio, a customer with a booking, and two entries of a seed type: one of
/// the customer's own, one of the booking. Every table that can be rebuilt is referenced.
fn database_with_linked_entries(tmp: &tempfile::TempDir) -> (Database, Vec<CalendarEntry>) {
    let db = open(tmp);
    let studio = add_studio(&db, "A");
    let customer = add_customer(&db, "Anna");
    let booking = add_booking(&db, customer);
    let entries = [EntryLink::Standalone(Some(customer)), EntryLink::Booking(booking)].map(|link| {
        db.add_entry(
            &NewEntry {
                link,
                ..new_entry(studio, Some(SEED_ENTRY_TYPES[4].0), ten_to_eleven())
            },
            TODAY,
        )
        .unwrap()
    });
    (db, entries.into())
}

/// The customers and bookings as stored, each row as one text.
fn customers_and_bookings(db: &Database) -> Vec<String> {
    let sql = "SELECT hex(id) || name || email || phone || notes FROM customers
        UNION ALL SELECT hex(id) || hex(customer_id) || day || people || title || note || status || paid
            FROM bookings";
    let mut stmt = db.connection().prepare(sql).unwrap();
    let rows = stmt.query_map([], |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

/// The names of all indexes the migrations made.
fn indexes(db: &Database) -> Vec<String> {
    let sql = "SELECT name FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL ORDER BY name";
    let mut stmt = db.connection().prepare(sql).unwrap();
    let rows = stmt.query_map([], |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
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

// Dropping a table deletes its rows first while foreign keys are on, and counts every row that loses its studio, type,
// customer or booking as a violation. Deferred, the count is checked at the commit; inserting the rows back into the
// table of the same name counts them down again. The drop takes the table's indexes with it.
// The pragma lasts until the commit, so in the case with all rebuilds the later ones' own pragmas change nothing;
// the single cases show that each rebuild works with its own.
#[rstest]
#[case::studios(&[REBUILD_STUDIOS])]
#[case::types(&[REBUILD_TYPES])]
#[case::customers(&[REBUILD_CUSTOMERS])]
#[case::bookings(&[REBUILD_BOOKINGS])]
#[case::all(&[REBUILD_STUDIOS, REBUILD_TYPES, REBUILD_CUSTOMERS, REBUILD_BOOKINGS])]
fn rebuilding_a_referenced_table_with_deferred_foreign_keys_keeps_the_entries(#[case] rebuilds: &[&str]) {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, entries) = database_with_linked_entries(&tmp);
    let studios = db.studios().unwrap();
    let types = db.entry_types().unwrap();
    let others = customers_and_bookings(&db);
    let indexes_before = indexes(&db);
    let migrations: Vec<String> = rebuilds.iter().map(|rebuild| format!("{DEFER}{rebuild}")).collect();

    let result = migrate_with(&mut db, &migrations);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(db.entries_in(&everything()).unwrap(), entries);
    assert_eq!(db.studios().unwrap(), studios);
    assert_eq!(db.entry_types().unwrap(), types);
    assert_eq!(customers_and_bookings(&db), others);
    assert_eq!(indexes(&db), indexes_before);
    let violations: i64 = db
        .connection()
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(violations, 0);
}

// Without the pragma the drop's implicit delete breaks the entries' references at once, and the run rolls back.
#[rstest]
#[case::studios(REBUILD_STUDIOS)]
#[case::types(REBUILD_TYPES)]
#[case::customers(REBUILD_CUSTOMERS)]
#[case::bookings(REBUILD_BOOKINGS)]
fn rebuilding_a_referenced_table_without_deferred_foreign_keys_fails_and_keeps_everything(#[case] rebuild: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, entries) = database_with_linked_entries(&tmp);

    let result = migrate_with(&mut db, &[rebuild.to_owned()]);

    let next = MIGRATIONS.len() + 1;
    assert!(
        matches!(&result, Err(StorageError::Migrate { version, source, .. })
            if *version as usize == next && source.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), entries);
}

// The rule's safety net: a rebuild that loses a row an entry references still fails, at the commit, and the whole run
// rolls back.
#[test]
fn a_deferred_rebuild_that_loses_a_referenced_row_fails_and_keeps_everything() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, entries) = database_with_linked_entries(&tmp);
    let losing = REBUILD_STUDIOS.replace("FROM studios_copy;", "FROM studios_copy WHERE 0;");

    let result = migrate_with(&mut db, &[format!("{DEFER}{losing}")]);

    assert!(
        matches!(&result, Err(StorageError::Migrate { source, .. })
            if source.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), entries);
}

// Measured with SQLite 3.55.0: renaming a new table onto the referenced name does not count the violations of the
// drop down again, so this common recipe fails at the commit even with the pragma. The rule forbids it.
#[test]
fn renaming_a_new_table_onto_a_referenced_name_fails_even_with_deferred_foreign_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut db, entries) = database_with_linked_entries(&tmp);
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
    assert_eq!(db.entries_in(&everything()).unwrap(), entries);
}
