//! Schema migrations: an ordered list of SQL batches; `PRAGMA user_version` holds how many have been applied.

use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};

use crate::StorageError;

/// The app's schema migrations, oldest first. Append only: never edit or reorder an entry that was released.
///
/// The rebuild rule. A migration runs inside the migration transaction with `foreign_keys` ON, which it cannot switch
/// off there. So references to other tables never have an `ON DELETE` (or `ON UPDATE`) action: dropping a table deletes
/// its rows first, which would delete (`CASCADE`) or unlink (`SET NULL`) every row that names them, such as every
/// calendar entry. A migration that rebuilds a referenced table (`studios`, `entry_types`, `customers`, `bookings`),
/// e.g. to change a CHECK, takes exactly these steps:
/// 1. `PRAGMA defer_foreign_keys = ON;` as its first statement: the drop's violations are counted, and checked only
///    at the commit (the pragma ends with the transaction);
/// 2. `CREATE TABLE t_copy AS SELECT … FROM t;` a plain copy of the rows;
/// 3. `DROP TABLE t;`
/// 4. `CREATE TABLE t (…)` again under its own name, with the new definition;
/// 5. `INSERT INTO t (…) SELECT … FROM t_copy;` which counts the violations down again;
/// 6. `CREATE INDEX …` again for each index the table had: the drop took them with it;
/// 7. `DROP TABLE t_copy;`
///
/// Never create `t_new` and rename it onto `t`: a rename does not count the violations down, so the commit fails
/// (measured with SQLite 3.55.0). A rebuild that loses a referenced row fails at the commit too, and the whole run
/// rolls back. Tests: `rebuilding_a_referenced_table_with_deferred_foreign_keys_keeps_the_entries` and its neighbours
/// in `entries/rebuild_tests.rs`.
pub(crate) const MIGRATIONS: &[&str] = &[
    // 1: studios. `id` is a UUIDv7 the app makes, stored as its 16 bytes (ADR 0011); typeof() too, because length()
    // counts the characters of a TEXT and the digits of an INTEGER. WITHOUT ROWID: the id is the primary key and the
    // rows are small. `position` is the user's order, 0-based and contiguous; names are not
    // unique. length() stops at a NUL, so NULs are refused on their own (StudioName never contains one).
    "CREATE TABLE studios (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100 AND instr(name, char(0)) = 0),
        position INTEGER NOT NULL
    ) WITHOUT ROWID;",
    // 2: studio colours (ADR 0012). The stored value is the colour's key, never RGB. The DEFAULT exists because
    // ADD COLUMN with NOT NULL needs one; it gives the studios that exist now blue. Adding a colour later needs a
    // table rebuild, because SQLite cannot alter a CHECK.
    "ALTER TABLE studios ADD COLUMN color TEXT NOT NULL DEFAULT 'blue'
        CHECK (color IN ('red','orange','yellow','green','teal','blue','purple','pink'));",
    // 3: entry types and entries (ADR 0013), under their first names `booking_types` and `bookings`; migration 4
    // renames the tables.
    // `booking_types` is ordered like `studios` (id, contiguous `position`); its names are unique ignoring case,
    // which the app checks (`TypeName::same_as`), not SQL. The five seeds have the fixed ids of
    // `oh3_core::SEED_ENTRY_TYPES` (a test compares them).
    // A calendar entry's time is the half-open range [starts_at, ends_at) in UTC Unix seconds; typeof() because the
    // INTEGER affinity keeps a text that is no number as text. `type_id` NULL: no type (its type was deleted).
    // A calendar entry lies within one Berlin day (ADR 0013), so it lasts at most 25 hours (90000 s, the fall-back
    // day); the range read (`entries_in`) relies on that bound.
    // The text columns are checked by the app's rules (EntryDetails), not by SQL; reading checks them again.
    // The references have no ON DELETE action, on purpose: see the rebuild rule above. `delete_studio` and
    // `delete_entry_type` delete or untype the entries themselves, in their transaction.
    "CREATE TABLE booking_types (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 50 AND instr(name, char(0)) = 0),
        striped INTEGER NOT NULL DEFAULT 0 CHECK (striped IN (0, 1)),
        position INTEGER NOT NULL
    ) WITHOUT ROWID;
    INSERT INTO booking_types (id, name, striped, position) VALUES
        (X'01a26cb3000070008000000000000001', 'Fotoshooting', 0, 0),
        (X'01a26cb3000070008000000000000002', 'Mietstudio', 0, 1),
        (X'01a26cb3000070008000000000000003', 'All-You-Can-Shoot', 0, 2),
        (X'01a26cb3000070008000000000000004', 'Blockiert', 0, 3),
        (X'01a26cb3000070008000000000000005', 'Event', 0, 4);
    CREATE TABLE bookings (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        studio_id BLOB NOT NULL REFERENCES studios (id),
        type_id BLOB REFERENCES booking_types (id),
        starts_at INTEGER NOT NULL CHECK (typeof(starts_at) = 'integer'),
        ends_at INTEGER NOT NULL
            CHECK (typeof(ends_at) = 'integer' AND ends_at > starts_at AND ends_at - starts_at <= 90000),
        title TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        customer_name TEXT NOT NULL DEFAULT '',
        customer_phone TEXT NOT NULL DEFAULT '',
        customer_email TEXT NOT NULL DEFAULT '',
        people INTEGER CHECK (people IS NULL OR (typeof(people) = 'integer' AND people BETWEEN 1 AND 999))
    ) WITHOUT ROWID;
    CREATE INDEX bookings_by_start ON bookings (starts_at);
    CREATE INDEX bookings_by_studio ON bookings (studio_id, starts_at);
    CREATE INDEX bookings_by_type ON bookings (type_id);",
    // 4: customers, bookings (one customer, one day, any number of entries; ADR 0014), and entries that are part of a
    // booking or stand alone. The tables of version 3 get the names the code uses: `booking_types` becomes
    // `entry_types`, its `bookings` become `calendar_entries` and lose the customer texts and the number of people.
    // The old `bookings` (the child) goes before `booking_types` (its parent), so the drops break no reference and the
    // foreign keys need no deferring. Its rows wait in a plain copy, because the new `bookings` takes the name and
    // must exist before an entry is inserted.
    // `customers` and `bookings` rows are never deleted: `archived_at` (UTC Unix seconds) is set instead. An entry has
    // no such column: it counts as archived when its booking is. At most one of an entry's `customer_id` and
    // `booking_id` is set. `day` is a Berlin date as ISO text; date() gives NULL or another text for everything that is
    // not a day of the years 0000 to 9999 written YYYY-MM-DD. `status` is the status' key; adding one later needs a
    // table rebuild. Emails are unique among the customers not archived, which the app checks, not SQL.
    "CREATE TABLE entry_types (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 50 AND instr(name, char(0)) = 0),
        striped INTEGER NOT NULL DEFAULT 0 CHECK (striped IN (0, 1)),
        position INTEGER NOT NULL
    ) WITHOUT ROWID;
    INSERT INTO entry_types (id, name, striped, position) SELECT id, name, striped, position FROM booking_types;
    CREATE TABLE customers (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100 AND instr(name, char(0)) = 0),
        email TEXT NOT NULL DEFAULT '',
        phone TEXT NOT NULL DEFAULT '',
        notes TEXT NOT NULL DEFAULT '',
        archived_at INTEGER CHECK (archived_at IS NULL OR typeof(archived_at) = 'integer')
    ) WITHOUT ROWID;
    CREATE TABLE bookings_copy AS
        SELECT id, studio_id, type_id, starts_at, ends_at, title, note FROM bookings;
    DROP TABLE bookings;
    CREATE TABLE bookings (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        customer_id BLOB NOT NULL REFERENCES customers (id),
        day TEXT NOT NULL CHECK (date(day) IS day),
        people INTEGER CHECK (people IS NULL OR (typeof(people) = 'integer' AND people BETWEEN 1 AND 999)),
        title TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL CHECK (status IN ('requested','confirmed','paid','done','cancelled')),
        archived_at INTEGER CHECK (archived_at IS NULL OR typeof(archived_at) = 'integer')
    ) WITHOUT ROWID;
    CREATE TABLE calendar_entries (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        studio_id BLOB NOT NULL REFERENCES studios (id),
        type_id BLOB REFERENCES entry_types (id),
        starts_at INTEGER NOT NULL CHECK (typeof(starts_at) = 'integer'),
        ends_at INTEGER NOT NULL
            CHECK (typeof(ends_at) = 'integer' AND ends_at > starts_at AND ends_at - starts_at <= 90000),
        title TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        customer_id BLOB REFERENCES customers (id),
        booking_id BLOB REFERENCES bookings (id),
        CHECK (customer_id IS NULL OR booking_id IS NULL)
    ) WITHOUT ROWID;
    INSERT INTO calendar_entries (id, studio_id, type_id, starts_at, ends_at, title, note)
        SELECT id, studio_id, type_id, starts_at, ends_at, title, note FROM bookings_copy;
    DROP TABLE bookings_copy;
    DROP TABLE booking_types;
    CREATE INDEX entries_by_start ON calendar_entries (starts_at);
    CREATE INDEX entries_by_studio ON calendar_entries (studio_id, starts_at);
    CREATE INDEX entries_by_type ON calendar_entries (type_id);
    CREATE INDEX entries_by_customer ON calendar_entries (customer_id);
    CREATE INDEX entries_by_booking ON calendar_entries (booking_id);
    CREATE INDEX bookings_by_customer ON bookings (customer_id);
    CREATE INDEX bookings_by_day ON bookings (day);",
    // 5: entry type patterns (ADR 0015). The stored value is the pattern's key; a striped type gets `stripes`, every
    // other `plain`. The DEFAULT exists because ADD COLUMN with NOT NULL needs one. `striped` is dropped: no index,
    // view, trigger or other CHECK names it (SQLite refuses to drop such a column). Adding a pattern later needs a
    // table rebuild, because SQLite cannot alter a CHECK.
    "ALTER TABLE entry_types ADD COLUMN pattern TEXT NOT NULL DEFAULT 'plain'
        CHECK (pattern IN ('plain', 'stripes', 'reverse_stripes', 'dots', 'wide_stripes'));
    UPDATE entry_types SET pattern = 'stripes' WHERE striped = 1;
    ALTER TABLE entry_types DROP COLUMN striped;",
    // 6: a booking's payment is a flag of its own, and the status `paid` gives way to `editing` (ADR 0016). A new
    // CHECK needs a rebuild of `bookings`, which entries reference: by the rebuild rule above. A paid booking becomes
    // a confirmed one with `paid` set, every other keeps its status and is not paid; archived ones too.
    "PRAGMA defer_foreign_keys = ON;
    CREATE TABLE bookings_copy AS
        SELECT id, customer_id, day, people, title, note, status, archived_at FROM bookings;
    DROP TABLE bookings;
    CREATE TABLE bookings (
        id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob' AND length(id) = 16),
        customer_id BLOB NOT NULL REFERENCES customers (id),
        day TEXT NOT NULL CHECK (date(day) IS day),
        people INTEGER CHECK (people IS NULL OR (typeof(people) = 'integer' AND people BETWEEN 1 AND 999)),
        title TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL CHECK (status IN ('requested','confirmed','editing','done','cancelled')),
        archived_at INTEGER CHECK (archived_at IS NULL OR typeof(archived_at) = 'integer'),
        paid INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0, 1))
    ) WITHOUT ROWID;
    INSERT INTO bookings (id, customer_id, day, people, title, note, status, archived_at, paid)
        SELECT id, customer_id, day, people, title, note,
            CASE status WHEN 'paid' THEN 'confirmed' ELSE status END, archived_at, status = 'paid'
        FROM bookings_copy;
    CREATE INDEX bookings_by_customer ON bookings (customer_id);
    CREATE INDEX bookings_by_day ON bookings (day);
    DROP TABLE bookings_copy;",
    // 7: staffing (ADR 0018). Whether an entry type's entries keep a team member busy; the DEFAULT exists because
    // ADD COLUMN with NOT NULL needs one, and leaves every type unflagged. The seed "Fotoshooting" is flagged by its
    // fixed id (`SEED_ENTRY_TYPES`), not by its name: a renamed seed keeps its id, a deleted one flags nothing.
    // `planning` holds the studio's settings that every machine must agree on, in exactly one row (`id = 1`): the
    // number of people working, 1 to 9. typeof() because the INTEGER affinity keeps a text that is no number as text.
    "ALTER TABLE entry_types ADD COLUMN needs_person INTEGER NOT NULL DEFAULT 0 CHECK (needs_person IN (0, 1));
    UPDATE entry_types SET needs_person = 1 WHERE id = X'01a26cb3000070008000000000000001';
    CREATE TABLE planning (
        id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
        people_working INTEGER NOT NULL DEFAULT 1
            CHECK (typeof(people_working) = 'integer' AND people_working BETWEEN 1 AND 9)
    );
    INSERT INTO planning (id, people_working) VALUES (1, 1);",
];

/// The schema version this app knows: the number of migrations.
pub(crate) fn known_version(migrations: &[&str]) -> u32 {
    // A list of more than u32::MAX migrations cannot be written down.
    #[allow(clippy::expect_used)]
    u32::try_from(migrations.len()).expect("fewer than 2^32 migrations")
}

/// Reads the schema version. This is the first read of the file, so it also detects files that are no database.
pub(crate) fn current_version(conn: &Connection, path: &Path) -> Result<u32, StorageError> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|source| StorageError::Open {
            path: path.to_path_buf(),
            source,
        })
}

/// Refuses a schema written by a newer app version.
pub(crate) fn ensure_known(path: &Path, found: u32, known: u32) -> Result<(), StorageError> {
    if found > known {
        return Err(StorageError::SchemaTooNew {
            path: path.to_path_buf(),
            found,
            known,
        });
    }
    Ok(())
}

/// Brings the schema to the version `migrations` define, in one transaction: either every pending migration and the
/// version bump are committed, or nothing is.
///
/// The transaction takes the write lock first (`IMMEDIATE`) and only then reads the version, so a second app instance
/// starting at the same moment waits and then finds the schema already migrated instead of applying a migration twice.
pub(crate) fn migrate(conn: &mut Connection, path: &Path, migrations: &[&str]) -> Result<(), StorageError> {
    let known = known_version(migrations);
    let fail = |version| {
        move |source| StorageError::Migrate {
            path: path.to_path_buf(),
            version,
            source,
        }
    };
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|source| StorageError::Open {
            path: path.to_path_buf(),
            source,
        })?;
    let from = current_version(&tx, path)?;
    ensure_known(path, from, known)?;
    if from == known {
        return Ok(());
    }
    for (version, sql) in (1..).zip(migrations).skip(from as usize) {
        tx.execute_batch(sql).map_err(fail(version))?;
    }
    tx.pragma_update(None, "user_version", known).map_err(fail(known))?;
    tx.commit().map_err(fail(known))
}

#[cfg(test)]
mod version_4_tests;

#[cfg(test)]
mod version_5_tests;

#[cfg(test)]
mod version_6_tests;

#[cfg(test)]
mod version_7_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    fn version(conn: &Connection) -> u32 {
        current_version(conn, Path::new(":memory:")).unwrap()
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            == 1
    }

    #[test]
    fn known_version_counts_migrations() {
        assert_eq!(known_version(&["SELECT 1", "SELECT 2", "SELECT 3"]), 3);
    }

    #[test]
    fn applies_all_pending_migrations_in_order() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = ["CREATE TABLE a (x)", "CREATE TABLE b (y REFERENCES a (x))"];

        migrate(&mut conn, Path::new(":memory:"), &migrations).unwrap();

        assert!(table_exists(&conn, "a"));
        assert!(table_exists(&conn, "b"));
        assert_eq!(version(&conn), 2);
    }

    #[test]
    fn applies_only_migrations_after_the_current_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Re-running the first migration would fail because table a exists.
        conn.execute_batch("CREATE TABLE a (x); PRAGMA user_version = 1;")
            .unwrap();
        let migrations = ["CREATE TABLE a (x)", "CREATE TABLE b (y)"];

        migrate(&mut conn, Path::new(":memory:"), &migrations).unwrap();

        assert!(table_exists(&conn, "b"));
        assert_eq!(version(&conn), 2);
    }

    #[test]
    fn a_failed_migration_rolls_back_the_whole_run() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = [
            "CREATE TABLE a (x)",
            "CREATE TABLE b (y); INSERT INTO missing VALUES (1)",
        ];

        let err = migrate(&mut conn, Path::new(":memory:"), &migrations).unwrap_err();

        assert!(matches!(err, StorageError::Migrate { version: 2, .. }), "{err:?}");
        assert!(!table_exists(&conn, "a"));
        assert!(!table_exists(&conn, "b"));
        assert_eq!(version(&conn), 0);
    }

    #[test]
    fn migrate_refuses_a_newer_schema_and_changes_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA user_version = 5;").unwrap();
        let migrations = ["CREATE TABLE a (x)", "CREATE TABLE b (y)"];

        let err = migrate(&mut conn, Path::new(":memory:"), &migrations).unwrap_err();

        assert!(
            matches!(err, StorageError::SchemaTooNew { found: 5, known: 2, .. }),
            "{err:?}"
        );
        assert!(!table_exists(&conn, "a"));
        assert_eq!(version(&conn), 5);
    }

    /// Set by the busy handler of the connection under test once it waits for another connection's write lock.
    static WAITING_FOR_LOCK: AtomicBool = AtomicBool::new(false);

    fn note_waiting(_attempt: i32) -> bool {
        WAITING_FOR_LOCK.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(1));
        true
    }

    // Two app instances starting together: the other one migrates while this one waits for the write lock. This one
    // must then find the schema current instead of applying migration 1 again. The busy handler is the signal that it
    // waits. The static flag is safe because only this test registers `note_waiting`; don't reuse it in another test.
    #[test]
    fn a_migration_another_instance_applied_while_waiting_is_not_applied_again() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("db.sqlite3");
        let holder = Connection::open(&path).unwrap();
        holder.pragma_update(None, "journal_mode", "WAL").unwrap();
        holder.execute_batch("BEGIN IMMEDIATE;").unwrap();
        let mut waiter = Connection::open(&path).unwrap();
        waiter.busy_handler(Some(note_waiting)).unwrap();
        let path_for_waiter = path.clone();
        let migrating = std::thread::spawn(move || {
            migrate(&mut waiter, &path_for_waiter, &["CREATE TABLE a (x)"]).map(|()| version(&waiter))
        });

        let deadline = Instant::now() + Duration::from_secs(10);
        while !WAITING_FOR_LOCK.load(Ordering::SeqCst) {
            assert!(Instant::now() < deadline, "migrate never waited for the lock");
            std::thread::yield_now();
        }
        holder
            .execute_batch("CREATE TABLE a (x); PRAGMA user_version = 1; COMMIT;")
            .unwrap();

        assert_eq!(migrating.join().unwrap().unwrap(), 1);
    }

    #[test]
    fn newer_schema_is_refused() {
        let err = ensure_known(Path::new("db"), 4, 3).unwrap_err();
        assert!(
            matches!(err, StorageError::SchemaTooNew { found: 4, known: 3, .. }),
            "{err:?}"
        );
    }

    #[test]
    fn known_or_older_schema_is_accepted() {
        assert!(ensure_known(Path::new("db"), 3, 3).is_ok());
        assert!(ensure_known(Path::new("db"), 0, 3).is_ok());
    }
}
