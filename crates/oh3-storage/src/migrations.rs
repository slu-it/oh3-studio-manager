//! Schema migrations: an ordered list of SQL batches; `PRAGMA user_version` holds how many have been applied.

use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};

use crate::StorageError;

/// The app's schema migrations, oldest first. Append only: never edit or reorder an entry that was released.
pub(crate) const MIGRATIONS: &[&str] = &[];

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
mod tests {
    use super::*;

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
