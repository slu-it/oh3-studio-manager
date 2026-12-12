use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use crate::StorageError;
use crate::migrations::{MIGRATIONS, current_version, ensure_known, known_version, migrate};

/// How long a write waits for another connection's lock before failing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// File name of the database inside the data directory.
pub const DATABASE_FILE_NAME: &str = "oh3-studio-manager.sqlite3";

/// The app's open SQLite database, migrated to the schema this app knows.
#[derive(Debug)]
pub struct Database {
    // Holds the connection open for the app's lifetime; the first feature with tables reads it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "no tables yet; read by the first feature with tables")
    )]
    conn: Connection,
    path: PathBuf,
}

impl Database {
    /// Opens (creating if needed) [`DATABASE_FILE_NAME`] in `dir`, creating `dir` and its parents first.
    ///
    /// # Errors
    /// As [`Database::open`], plus [`StorageError::CreateDir`].
    pub fn open_in(dir: &Path) -> Result<Self, StorageError> {
        std::fs::create_dir_all(dir).map_err(|source| StorageError::CreateDir {
            path: dir.to_path_buf(),
            source,
        })?;
        Self::open(&dir.join(DATABASE_FILE_NAME))
    }

    /// Opens (creating if needed) the database file at `path` and migrates it.
    ///
    /// A file that is no SQLite database, or whose schema is newer than this app knows, is refused before anything is
    /// written to it. (Closing the connection may still fold a `-wal` file a newer version left behind into the main
    /// file; its contents stay the same.)
    ///
    /// # Errors
    /// [`StorageError::Open`], [`StorageError::SchemaTooNew`], [`StorageError::Migrate`].
    pub fn open(path: &Path) -> Result<Self, StorageError> {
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
        conn.pragma_update(None, "journal_mode", "WAL").map_err(open_err)?;
        conn.pragma_update(None, "foreign_keys", true).map_err(open_err)?;
        migrate(&mut conn, path, MIGRATIONS)?;
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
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
    fn open_waits_for_another_connections_lock_instead_of_failing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(DATABASE_FILE_NAME);
        let holder = Connection::open(&path).unwrap();
        // A fresh file uses the rollback journal, where an exclusive lock blocks even the first read of open().
        holder
            .execute_batch("CREATE TABLE t (x); BEGIN EXCLUSIVE; INSERT INTO t VALUES (1);")
            .unwrap();
        let (locked_tx, locked_rx) = std::sync::mpsc::channel();
        let release = std::thread::spawn(move || {
            locked_rx.recv().unwrap();
            // Release while open() waits: 300 ms is far below the 5 s busy timeout, so a slow runner can only make
            // open() start after the release (then the test proves less), never fail falsely. Shown red with a zero
            // busy timeout: open() then fails with "database is locked".
            std::thread::sleep(std::time::Duration::from_millis(300));
            holder.execute_batch("COMMIT;").unwrap();
        });
        locked_tx.send(()).unwrap();

        let opened = Database::open(&path);

        release.join().unwrap();
        assert!(opened.is_ok(), "{:?}", opened.err());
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
