use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::ZonedDateTime;
use rusqlite::types::FromSql;
use rusqlite::{Connection, OptionalExtension, ToSql, Transaction, TransactionBehavior};

use crate::backup::write_backup;
use crate::migrations::{MIGRATIONS, current_version, ensure_known, known_version, migrate};
use crate::{BackupKind, BackupTarget, StorageError};

/// How long a write waits for another connection's lock before failing.
pub(crate) const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// File name of the database inside the data directory.
pub const DATABASE_FILE_NAME: &str = "oh3-studio-manager.sqlite3";

/// Wraps a failed statement.
pub(crate) fn query(source: rusqlite::Error) -> StorageError {
    StorageError::Query { source }
}

/// Deletes row `id` of `table` and moves the rows after it up, so `position` stays 0..n-1. `table` is a table the
/// user orders (an `id` and a contiguous `position`), written in the code, never user input. Returns false if there
/// is no such row; nothing was changed then.
pub(crate) fn delete_ordered(tx: &Transaction<'_>, table: &'static str, id: impl ToSql) -> Result<bool, StorageError> {
    let position: Option<i64> = tx
        .query_row(
            &format!("DELETE FROM {table} WHERE id = ?1 RETURNING position"),
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(query)?;
    let Some(position) = position else {
        return Ok(false);
    };
    tx.execute(
        &format!("UPDATE {table} SET position = position - 1 WHERE position > ?1"),
        [position],
    )
    .map_err(query)?;
    Ok(true)
}

/// Puts the rows of `table` (as in [`delete_ordered`]) in exactly the order of `order`. Returns false if `order` does
/// not list every stored id exactly once; nothing was changed then.
pub(crate) fn reorder<Id: ToSql + FromSql + Ord + Clone>(
    tx: &Transaction<'_>,
    table: &'static str,
    order: &[Id],
) -> Result<bool, StorageError> {
    let mut stored: Vec<Id> = tx
        .prepare(&format!("SELECT id FROM {table}"))
        .map_err(query)?
        .query_map([], |row| row.get(0))
        .map_err(query)?
        .collect::<Result<_, _>>()
        .map_err(query)?;
    let mut given = order.to_vec();
    stored.sort_unstable();
    given.sort_unstable();
    // Equal sorted lists: every stored id exactly once, nothing else.
    if stored != given {
        return Ok(false);
    }
    // No UNIQUE index on position, so positions may collide while this loop runs.
    let mut update = tx
        .prepare(&format!("UPDATE {table} SET position = ?1 WHERE id = ?2"))
        .map_err(query)?;
    for (position, id) in (0_i64..).zip(order) {
        update.execute((position, id)).map_err(query)?;
    }
    Ok(true)
}

/// Creates `dir` and its parents.
fn create_dir(dir: &Path) -> Result<(), StorageError> {
    std::fs::create_dir_all(dir).map_err(|source| StorageError::CreateDir {
        path: dir.to_path_buf(),
        source,
    })
}

/// Writes a `pre-update` backup of the file at schema version `found` into the first of `targets` that works, if the
/// file is older than this app's schema and not new (versions 1 to known - 1). `conn` has written nothing yet.
///
/// # Errors
/// [`StorageError::PreUpdateBackup`] with every target tried and its error, when none worked (or none was given).
fn back_up_before_update(
    conn: &Connection,
    dir: &Path,
    found: u32,
    targets: &[BackupTarget],
    now: &ZonedDateTime,
) -> Result<(), StorageError> {
    if !(1..known_version(MIGRATIONS)).contains(&found) {
        return Ok(());
    }
    let mut attempts = Vec::new();
    for target in targets {
        match write_backup(conn, dir, target, BackupKind::PreUpdate, now) {
            Ok(_) => return Ok(()),
            Err(error) => attempts.push((target.path().to_path_buf(), error.to_string())),
        }
    }
    Err(StorageError::PreUpdateBackup { attempts })
}

/// The app's open SQLite database, migrated to the schema this app knows.
#[derive(Debug)]
pub struct Database {
    // Held open for the app's lifetime; the per-table modules (e.g. `studios.rs`) query it.
    pub(crate) conn: Connection,
    path: PathBuf,
}

impl Database {
    /// Opens (creating if needed) [`DATABASE_FILE_NAME`] in `dir`, creating `dir` and its parents first. Like
    /// [`Database::open`] it migrates without a `pre-update` backup, for the tests and the seed example; the app uses
    /// [`Database::open_in_with_backup`].
    ///
    /// # Errors
    /// As [`Database::open`], plus [`StorageError::CreateDir`].
    pub fn open_in(dir: &Path) -> Result<Self, StorageError> {
        create_dir(dir)?;
        Self::open(&dir.join(DATABASE_FILE_NAME))
    }

    /// Opens (creating if needed) [`DATABASE_FILE_NAME`] in `dir` like [`Database::open_in`], and writes a
    /// `pre-update` backup into the first of `targets` that works before an older file is migrated (ADR 0024).
    ///
    /// # Errors
    /// As [`Database::open_in`], plus [`StorageError::PreUpdateBackup`].
    pub fn open_in_with_backup(
        dir: &Path,
        targets: &[BackupTarget],
        now: &ZonedDateTime,
    ) -> Result<Self, StorageError> {
        create_dir(dir)?;
        Self::open_with(&dir.join(DATABASE_FILE_NAME), |conn, found| {
            back_up_before_update(conn, dir, found, targets, now)
        })
    }

    /// Opens (creating if needed) the database file at `path` and migrates it, without a `pre-update` backup: this serves
    /// the tests and the seed example. The app opens with [`Database::open_in_with_backup`] (`docs/safety.md`).
    ///
    /// A file that is no SQLite database, or whose schema is newer than this app knows, is refused before anything is
    /// written to it. (Closing the connection may still fold a `-wal` file a newer version left behind into the main
    /// file; its contents stay the same.)
    ///
    /// # Errors
    /// [`StorageError::Open`], [`StorageError::SchemaTooNew`], [`StorageError::Migrate`].
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        Self::open_with(path, |_, _| Ok(()))
    }

    /// [`Database::open`], with `before_write` run on the connection and the file's schema version after the
    /// read-only checks and before anything is written.
    fn open_with(
        path: &Path,
        before_write: impl FnOnce(&Connection, u32) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        let open_err = |source| StorageError::Open {
            path: path.to_path_buf(),
            source,
        };
        let mut conn = Connection::open(path).map_err(open_err)?;
        // Before the first read: another instance may hold a lock (writes nothing to the file).
        conn.busy_timeout(BUSY_TIMEOUT).map_err(open_err)?;
        // Read-only checks next: nothing may be written to a file this app must not touch.
        let found = current_version(&conn, path)?;
        ensure_known(path, found, known_version(MIGRATIONS))?;
        before_write(&conn, found)?;
        conn.pragma_update(None, "journal_mode", "WAL").map_err(open_err)?;
        conn.pragma_update(None, "foreign_keys", true).map_err(open_err)?;
        migrate(&mut conn, path, MIGRATIONS)?;
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Starts a transaction that takes the write lock at once (`IMMEDIATE`): no other connection (a second app
    /// instance) can write between the transaction's reads and its writes, and there is no later read→write lock
    /// upgrade, which under WAL fails with `SQLITE_BUSY` at once instead of waiting for the busy timeout.
    ///
    /// `&self` suffices: the per-table methods never nest transactions, which is what the borrow checker would
    /// otherwise prove.
    pub(crate) fn write_transaction(&self) -> Result<Transaction<'_>, StorageError> {
        Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate).map_err(query)
    }

    /// Starts a transaction for reads that belong together (`DEFERRED`): all of them see the file as it was at the
    /// first one, whatever another connection writes in between. It takes no write lock and ends when it is dropped.
    pub(crate) fn read_transaction(&self) -> Result<Transaction<'_>, StorageError> {
        Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred).map_err(query)
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(test)]
    pub(crate) fn connection(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(test)]
mod backup_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn pragma<T: rusqlite::types::FromSql>(db: &Database, name: &str) -> T {
        db.connection().pragma_query_value(None, name, |r| r.get(0)).unwrap()
    }

    #[test]
    fn open_in_creates_missing_dirs_and_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("a").join("b");

        let db = Database::open_in(&dir).unwrap();

        assert_eq!(db.path(), dir.join(DATABASE_FILE_NAME));
        assert!(dir.join(DATABASE_FILE_NAME).is_file());
    }

    #[test]
    fn open_in_reports_a_dir_that_cannot_be_created() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a-file");
        std::fs::write(&file, b"x").unwrap();

        let err = Database::open_in(&file.join("sub")).unwrap_err();

        assert!(matches!(err, StorageError::CreateDir { .. }), "{err:?}");
    }

    #[test]
    fn open_sets_wal_foreign_keys_and_busy_timeout() {
        let tmp = tempfile::tempdir().unwrap();

        let db = Database::open_in(tmp.path()).unwrap();

        assert_eq!(pragma::<String>(&db, "journal_mode"), "wal");
        assert_eq!(pragma::<i64>(&db, "foreign_keys"), 1);
        assert_eq!(pragma::<i64>(&db, "busy_timeout"), 5000);
    }

    #[test]
    fn open_migrates_to_the_known_version_and_reopening_keeps_data() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        db.connection()
            .execute_batch("CREATE TABLE kept (x); INSERT INTO kept VALUES (42);")
            .unwrap();
        drop(db);

        let db = Database::open_in(tmp.path()).unwrap();

        assert_eq!(pragma::<u32>(&db, "user_version"), known_version(MIGRATIONS));
        let x: i64 = db
            .connection()
            .query_row("SELECT x FROM kept", [], |r| r.get(0))
            .unwrap();
        assert_eq!(x, 42);
    }

    #[test]
    fn newer_schema_is_refused_and_the_file_left_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(DATABASE_FILE_NAME);
        let newer = known_version(MIGRATIONS) + 1;
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(&format!("CREATE TABLE future (x); PRAGMA user_version = {newer};"))
                .unwrap();
        }
        let before = std::fs::read(&path).unwrap();

        let err = Database::open(&path).unwrap_err();

        assert!(
            matches!(err, StorageError::SchemaTooNew { found, .. } if found == newer),
            "{err:?}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!tmp.path().join(format!("{DATABASE_FILE_NAME}-wal")).exists());
    }

    #[test]
    fn a_file_that_is_no_database_is_refused_and_left_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(DATABASE_FILE_NAME);
        let garbage = "this is not an SQLite database\n".repeat(64);
        std::fs::write(&path, &garbage).unwrap();

        let err = Database::open(&path).unwrap_err();

        assert!(matches!(err, StorageError::Open { .. }), "{err:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), garbage);
    }
}
