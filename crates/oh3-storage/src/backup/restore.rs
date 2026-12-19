//! Checking and staging a picked file for a restore, and swapping it in (ADR 0024).

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, ErrorCode, OpenFlags};

use super::write::{
    copy_file, io_at, quick_check, quick_check_on, remove_if_there, staging_file, sync_dir, vacuum_into,
};
use crate::migrations::{MIGRATIONS, known_version};
use crate::{DATABASE_FILE_NAME, StorageError};

/// Why a picked file cannot be restored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotRestorable {
    /// A `-wal` file lies beside it: a program still has it open, or left changes the file alone lacks.
    #[error("a -wal file lies beside it, so it is still in use or incomplete")]
    InUse,
    /// It is no SQLite database.
    #[error("it is no SQLite database")]
    NotDatabase,
    /// Its `quick_check` failed with this text.
    #[error("its check failed: {0}")]
    Damaged(String),
    /// It has schema version 0: no database of this app.
    #[error("it holds no schema of this app (schema version 0)")]
    NoSchema,
    /// A newer app version wrote it.
    #[error("it has schema version {found}, but this app knows only up to {known}")]
    TooNew { found: u32, known: u32 },
}

/// A picked file, checked and copied into the staging folder, ready for [`swap_in()`].
#[derive(Debug)]
pub struct StagedRestore {
    path: PathBuf,
    version: u32,
}

impl StagedRestore {
    /// The staged copy: `<data folder>/backup-staging/restore.sqlite3`.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The schema version the picked file has: 1 to the version this app knows.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }
}

/// The copy of the picked file that is checked, in the staging folder; removed afterwards whatever the outcome.
const SOURCE_COPY_NAME: &str = "restore-source.sqlite3";

/// The staged file [`swap_in()`] renames over the database, in the staging folder.
const STAGED_NAME: &str = "restore.sqlite3";

/// Checks the picked file and stages a copy of it for [`swap_in()`] (ADR 0024).
///
/// It reads only `picked` and writes only into the staging folder of `data_dir`: it copies `picked` to
/// `restore-source.sqlite3`, checks that copy (SQLite, `quick_check`, schema version from 1 to the known one), and
/// copies it with `VACUUM INTO` to `restore.sqlite3`, checked again. The source copy (writable whatever the picked
/// file's mode, so its connection removes the side files it makes) is removed with any side file whatever the outcome,
/// the staged file on any failure.
///
/// # Errors
/// [`StorageError::NotRestorable`] naming `picked`, [`StorageError::BackupIo`], [`StorageError::BackupCheck`] (the
/// staged copy), [`StorageError::Query`] (`VACUUM INTO` failed).
pub fn stage_restore(data_dir: &Path, picked: &Path) -> Result<StagedRestore, StorageError> {
    let refuse = |reason| StorageError::NotRestorable {
        path: picked.to_path_buf(),
        reason,
    };
    if side_file(picked, "-wal").exists() {
        return Err(refuse(NotRestorable::InUse));
    }
    let source = staging_file(data_dir, SOURCE_COPY_NAME)?;
    let staged = staging_file(data_dir, STAGED_NAME)?;
    let result = copy_file(picked, &source).and_then(|copy| {
        drop(copy);
        stage_checked(&source, &staged, picked)
    });
    remove_with_side_files(&source);
    match result {
        Ok(version) => Ok(StagedRestore { path: staged, version }),
        Err(error) => {
            remove_if_there(&staged);
            Err(error)
        }
    }
}

/// Checks the copy `source` of `picked` and copies it to `staged`; returns its schema version.
fn stage_checked(source: &Path, staged: &Path, picked: &Path) -> Result<u32, StorageError> {
    let refuse = |reason| StorageError::NotRestorable {
        path: picked.to_path_buf(),
        reason,
    };
    // Read-write without create: the copy may be a WAL file, and the last read-write connection removes the side
    // files it makes. Only reads and `VACUUM INTO` run on it.
    let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|error| refuse(reason_of(&error)))?;
    // The first read: it finds out whether the file is an SQLite database at all.
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| refuse(reason_of(&error)))?;
    quick_check_on(&conn).map_err(|detail| refuse(NotRestorable::Damaged(detail)))?;
    let version = restorable_version(version, known_version(MIGRATIONS)).map_err(refuse)?;
    vacuum_into(&conn, staged)?;
    drop(conn);
    quick_check(staged).map_err(|detail| StorageError::BackupCheck {
        path: staged.to_path_buf(),
        detail,
    })?;
    Ok(version)
}

/// The schema version a restore accepts: from 1 to `known`.
fn restorable_version(found: i64, known: u32) -> Result<u32, NotRestorable> {
    let Some(found) = u32::try_from(found).ok().filter(|found| *found >= 1) else {
        return Err(NotRestorable::NoSchema);
    };
    if found > known {
        return Err(NotRestorable::TooNew { found, known });
    }
    Ok(found)
}

/// Why a file cannot be read as a database: it is none, or it is damaged.
fn reason_of(error: &rusqlite::Error) -> NotRestorable {
    if error.sqlite_error_code() == Some(ErrorCode::NotADatabase) {
        NotRestorable::NotDatabase
    } else {
        NotRestorable::Damaged(error.to_string())
    }
}

/// Removes `path` and the side files a connection may have left beside it.
fn remove_with_side_files(path: &Path) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        remove_if_there(&side_file(path, suffix));
    }
}

/// `path` with `suffix` appended to its file name: `x.sqlite3-wal`.
fn side_file(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Renames the staged file over the database file in `data_dir` and syncs the folder: the one rename that replaces a
/// file (`safety.md`; the UI asks first, ADR 0024). Once the rename worked, the swap is done: a failed folder sync is
/// logged with `tracing`, not returned.
///
/// The caller has closed every connection to the database. A `-wal` or `-shm` beside it means some connection or
/// program still has it open, a stale `-wal` would be applied to the restored file and a hot `-journal` rolled back
/// into it: with any of the three nothing is changed, and the side files are never deleted here.
///
/// # Errors
/// [`StorageError::DatabaseInUse`], [`StorageError::BackupIo`].
// By value: after the swap the staged file is gone, so the handle must not outlive the call.
#[allow(clippy::needless_pass_by_value)]
pub fn swap_in(data_dir: &Path, staged: StagedRestore) -> Result<(), StorageError> {
    let database = data_dir.join(DATABASE_FILE_NAME);
    if ["-wal", "-shm", "-journal"]
        .iter()
        .any(|suffix| side_file(&database, suffix).exists())
    {
        return Err(StorageError::DatabaseInUse { path: database });
    }
    // `VACUUM INTO` need not sync its file; the rename must not land before the data.
    fs::File::open(&staged.path)
        .and_then(|file| file.sync_all())
        .map_err(io_at(&staged.path))?;
    fs::rename(&staged.path, &database).map_err(io_at(&database))?;
    // The restored file is live from here on: a failed folder sync is logged, and the swap counts as done.
    sync_dir(data_dir);
    Ok(())
}

#[cfg(test)]
mod tests;
