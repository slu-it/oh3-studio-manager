//! A database file of an older schema version, for the tests of the pre-update backup. Not a module of `tests/common`:
//! the unit tests (`src/test_support.rs`) and `tests/window_backup.rs` each include it with `#[path]`.
// Test helper: a failed unwrap is a test failure.
#![allow(clippy::unwrap_used)]
// Each includer uses a different part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use oh3_storage::{DATABASE_FILE_NAME, Database};

/// Creates the database in `data_dir` as the baseline of release 1.0 left it: schema version 1, with the planning
/// without a break or rest days and the entry types with the flag `needs_person` instead of the role. The studio
/// "Alt" is in it. Returns the file. Built by undoing migrations 2 to 4 of a current file: the columns they add are
/// dropped, the one migration 3 drops is added again.
pub(crate) fn make_version_one(data_dir: &Path) -> PathBuf {
    let db = Database::open_in(data_dir).unwrap();
    drop(db);
    let path = data_dir.join(DATABASE_FILE_NAME);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "ALTER TABLE planning DROP COLUMN rest_days;
        ALTER TABLE planning DROP COLUMN break_minutes;
        ALTER TABLE entry_types ADD COLUMN needs_person INTEGER NOT NULL DEFAULT 0 CHECK (needs_person IN (0, 1));
        UPDATE entry_types SET needs_person = 1 WHERE staffing = 'binds';
        ALTER TABLE entry_types DROP COLUMN staffing;
        INSERT INTO studios (id, name, position, color) VALUES (randomblob(16), 'Alt', 0, 'blue');
        PRAGMA user_version = 1;",
    )
    .unwrap();
    path
}

/// The `user_version` of the file at `path`, read without changing it.
pub(crate) fn version_of(path: &Path) -> u32 {
    rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

/// The names of the studios in the file at `path`, in the user's order.
pub(crate) fn studios_in(path: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.prepare("SELECT name FROM studios ORDER BY position")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
