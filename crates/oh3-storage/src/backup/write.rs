//! Writing a backup of the live database into a folder (ADR 0024).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use jiff::ZonedDateTime;
use rusqlite::{Connection, OpenFlags};

use super::name::{BackupKind, BackupName};
use super::retention::{Pruned, prune, remove_stale_temps};
use crate::StorageError;
use crate::database::{BUSY_TIMEOUT, DATABASE_FILE_NAME, query};

/// How old a temp file of ours must be before a backup removes it.
const STALE_TEMP_AGE: Duration = Duration::from_secs(3600);

/// The folder in the data folder where backups and restores are staged before they are copied or renamed.
pub const STAGING_DIR_NAME: &str = "backup-staging";

/// The default backup folder's name in the data folder.
pub const BACKUP_DIR_NAME: &str = "backups";

/// The default backup folder in `data_dir`, the one place that joins the two.
#[must_use]
pub fn default_backup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(BACKUP_DIR_NAME)
}

/// The folder a backup is written into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupTarget {
    /// The default folder; created with its parents when missing.
    Default(PathBuf),
    /// A folder the user picked; it must exist, and it is never created (a missing cloud drive must not become a
    /// local folder).
    Picked(PathBuf),
}

impl BackupTarget {
    /// The folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            BackupTarget::Default(path) | BackupTarget::Picked(path) => path,
        }
    }
}

/// A backup written.
#[derive(Debug)]
pub struct Written {
    /// Its name; `-N` when the plain name was taken.
    pub name: BackupName,
    /// The file.
    pub path: PathBuf,
    /// What the retention after it deleted and could not delete.
    pub pruned: Pruned,
}

/// The backup thread's own connection to the database file (ADR 0024). `Send`, not `Sync`: one thread owns it.
#[derive(Debug)]
pub struct BackupSource {
    conn: Connection,
    data_dir: PathBuf,
}

impl BackupSource {
    /// Opens the database file in `data_dir` read-write, never creating it, and reads `data_version` as the baseline.
    ///
    /// The connection only reads: read-write, so that whichever connection closes last removes `-wal` and `-shm`
    /// (ADR 0024).
    ///
    /// # Errors
    /// [`StorageError::Open`]: no database file, or it cannot be opened.
    pub fn open_in(data_dir: &Path) -> Result<Self, StorageError> {
        let path = data_dir.join(DATABASE_FILE_NAME);
        let open_err = |source| StorageError::Open {
            path: path.clone(),
            source,
        };
        // No SQLITE_OPEN_CREATE: a missing database is an error, never a new empty file.
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(open_err)?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(open_err)?;
        // No `PRAGMA query_only = ON`: `VACUUM INTO` fails under it ("attempt to write a readonly database"), measured
        // by `the_source_leaves_query_only_off_because_it_stops_vacuum_into`.
        let source = Self {
            conn,
            data_dir: data_dir.to_path_buf(),
        };
        // The baseline: changes before a connection's first read are not seen as changes.
        source.data_version()?;
        Ok(source)
    }

    /// The connection's `PRAGMA data_version`: it rises when another connection commits a change, not after this
    /// source's own backups.
    ///
    /// # Errors
    /// [`StorageError::Query`].
    pub fn data_version(&self) -> Result<i64, StorageError> {
        self.conn
            .pragma_query_value(None, "data_version", |row| row.get(0))
            .map_err(query)
    }

    /// Writes one backup of `kind` taken at `now` into `target` (ADR 0024): `VACUUM INTO` a staging file in the data
    /// folder's [`STAGING_DIR_NAME`], `quick_check` it, copy it into the folder as a synced temp file, rename that to the
    /// first free name (`-2`, `-3`, … when taken) and sync the folder, then prune the kind's backups there. Every
    /// failure removes the staging and temp files it made and deletes nothing else. Once the rename worked, the backup
    /// counts as written: a failed folder sync is logged with `tracing`, and a failed prune is reported in
    /// [`Written::pruned`].
    ///
    /// # Errors
    /// [`StorageError::BackupFolderMissing`] (a picked folder), [`StorageError::BackupIo`] (naming the file or folder),
    /// [`StorageError::BackupCheck`], [`StorageError::Query`] (`VACUUM INTO` failed).
    pub fn write(&self, target: &BackupTarget, kind: BackupKind, now: &ZonedDateTime) -> Result<Written, StorageError> {
        write_backup(&self.conn, &self.data_dir, target, kind, now)
    }
}

/// Writes one backup from `conn`, a connection to the database of `data_dir`, into `target` (ADR 0024): `VACUUM
/// INTO` a staging file in `data_dir`, check it, copy it into the folder as a temp file and rename that to the first
/// free name, then prune the kind's backups in the folder.
///
/// Every failure removes the staging and temp files it made and deletes nothing else. Once the rename worked, the
/// backup counts as written: a failed folder sync is only logged, and a failed prune is reported in
/// [`Written::pruned`].
///
/// # Errors
/// [`StorageError::BackupFolderMissing`] (a picked folder), [`StorageError::BackupIo`] (naming the file or folder),
/// [`StorageError::BackupCheck`], [`StorageError::Query`] (`VACUUM INTO` failed).
pub(crate) fn write_backup(
    conn: &Connection,
    data_dir: &Path,
    target: &BackupTarget,
    kind: BackupKind,
    now: &ZonedDateTime,
) -> Result<Written, StorageError> {
    let folder = ready_folder(target)?;
    let name = BackupName::new(now, kind);
    let staging = staging_file(data_dir, &name.file_name())?;
    let result = vacuum_into(conn, &staging)
        .and_then(|()| check(&staging))
        .and_then(|()| place(&staging, folder, &name, now));
    remove_if_there(&staging);
    let (name, path) = result?;
    let pruned = prune_after(folder, &name);
    Ok(Written { name, path, pruned })
}

/// Retention after `written`; a folder that cannot be read is reported as one failure, not as a failed backup.
fn prune_after(folder: &Path, written: &BackupName) -> Pruned {
    prune(folder, written).unwrap_or_else(|error| Pruned {
        deleted: Vec::new(),
        failed: vec![(folder.to_path_buf(), error)],
    })
}

/// The target folder, ready for a backup: the default one created when missing, a picked one only when it exists.
fn ready_folder(target: &BackupTarget) -> Result<&Path, StorageError> {
    match target {
        BackupTarget::Default(path) => {
            fs::create_dir_all(path).map_err(io_at(path))?;
        }
        BackupTarget::Picked(path) => {
            if !path.is_dir() {
                return Err(StorageError::BackupFolderMissing { path: path.clone() });
            }
        }
    }
    Ok(target.path())
}

/// The staging file `file_name` in the staging folder of `data_dir`, with the folder made and a leftover of the same
/// name removed (`VACUUM INTO` refuses an existing file).
pub(crate) fn staging_file(data_dir: &Path, file_name: &str) -> Result<PathBuf, StorageError> {
    let folder = data_dir.join(STAGING_DIR_NAME);
    fs::create_dir_all(&folder).map_err(io_at(&folder))?;
    let file = folder.join(file_name);
    remove_if_there(&file);
    Ok(file)
}

/// `VACUUM INTO` the file `into`.
pub(crate) fn vacuum_into(conn: &Connection, into: &Path) -> Result<(), StorageError> {
    let text = into.to_str().ok_or_else(|| StorageError::BackupIo {
        path: into.to_path_buf(),
        source: io::Error::new(io::ErrorKind::InvalidInput, "the path is not UTF-8"),
    })?;
    conn.execute("VACUUM INTO ?1", [text]).map(drop).map_err(query)
}

/// `quick_check` of the staging file, opened read-only.
fn check(staging: &Path) -> Result<(), StorageError> {
    quick_check(staging).map_err(|detail| StorageError::BackupCheck {
        path: staging.to_path_buf(),
        detail,
    })
}

/// Opens `path` read-only and runs `quick_check`: `Ok` when it reports exactly `ok`, else its report or the error.
pub(crate) fn quick_check(path: &Path) -> Result<(), String> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|error| error.to_string())?;
    quick_check_on(&conn)
}

/// `quick_check` on `conn`: `Ok` when it reports exactly `ok`, else its report. On a damaged file it may report rows
/// and then fail (measured: a page with an invalid type gives one row, then `SQLITE_CORRUPT`); the error then ends the
/// report.
pub(crate) fn quick_check_on(conn: &Connection) -> Result<(), String> {
    let mut statement = conn.prepare("PRAGMA quick_check").map_err(|error| error.to_string())?;
    let mut rows = statement.query([]).map_err(|error| error.to_string())?;
    let mut report = Vec::new();
    loop {
        match rows
            .next()
            .and_then(|row| row.map(|row| row.get::<_, String>(0)).transpose())
        {
            Ok(Some(line)) => report.push(line),
            Ok(None) => break,
            Err(error) => {
                report.push(error.to_string());
                break;
            }
        }
    }
    if report == ["ok"] {
        Ok(())
    } else {
        Err(report.join("\n"))
    }
}

/// Copies the staging file into `folder` as the temp file of `name`, syncs it, renames it to the first free name and
/// syncs the folder (a failed folder sync is only logged). Returns the name used and the file.
fn place(
    staging: &Path,
    folder: &Path,
    name: &BackupName,
    now: &ZonedDateTime,
) -> Result<(BackupName, PathBuf), StorageError> {
    // Housekeeping only: a folder that cannot be read fails at the copy below.
    let _ = remove_stale_temps(folder, system_time(now), STALE_TEMP_AGE);
    let temp = folder.join(name.temp_name());
    let placed = copy_synced(staging, &temp).and_then(|()| rename_to_free_name(&temp, folder, name));
    if placed.is_err() {
        remove_if_there(&temp);
    }
    let (name, path) = placed?;
    sync_dir(folder);
    Ok((name, path))
}

/// Copies `from` to `to` (replacing an old temp file of the same name) and syncs `to`.
fn copy_synced(from: &Path, to: &Path) -> Result<(), StorageError> {
    copy_file(from, to)?.sync_all().map_err(io_at(to))
}

/// Copies the contents of `from` into a new file `to`, replacing a file of that name, and returns it. The copy gets
/// the default mode, not `from`'s: a read-only picked file gives a writable copy. An error names the file that failed;
/// one while copying (reading or writing, which std does not tell apart) names `to` and says it copied from `from`.
pub(crate) fn copy_file(from: &Path, to: &Path) -> Result<fs::File, StorageError> {
    let mut source = fs::File::open(from).map_err(io_at(from))?;
    let mut file = fs::File::create(to).map_err(io_at(to))?;
    io::copy(&mut source, &mut file).map_err(|error| StorageError::BackupIo {
        path: to.to_path_buf(),
        source: io::Error::new(error.kind(), format!("copying from {}: {error}", from.display())),
    })?;
    Ok(file)
}

/// Renames `temp` to the first name of `name`, `-2`, `-3`, … that is free in `folder`; never onto an existing file.
fn rename_to_free_name(temp: &Path, folder: &Path, name: &BackupName) -> Result<(BackupName, PathBuf), StorageError> {
    for n in 1..=u32::MAX {
        let candidate = name.clone().with_n(n);
        let path = folder.join(candidate.file_name());
        // Right before the rename: a race needs a second instance writing the same kind in the same second.
        match fs::symlink_metadata(&path) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::rename(temp, &path).map_err(io_at(&path))?;
                return Ok((candidate, path));
            }
            Err(error) => return Err(StorageError::BackupIo { path, source: error }),
        }
    }
    Err(StorageError::BackupIo {
        path: folder.to_path_buf(),
        source: io::Error::new(
            io::ErrorKind::AlreadyExists,
            "every backup name of this second is taken",
        ),
    })
}

/// Syncs the folder `dir` after a rename in it that worked, so the rename survives a power cut. A failure (a folder
/// that cannot be opened for reading, a file system without folder sync) is logged, not returned: the renamed file is
/// there either way, as SQLite treats its own folder syncs.
pub(crate) fn sync_dir(dir: &Path) {
    if let Err(error) = fs::File::open(dir).and_then(|folder| folder.sync_all()) {
        tracing::warn!(path = %dir.display(), %error, "cannot sync the folder after a rename");
    }
}

/// Removes `path` if it is there; a file that cannot be removed is left for the next run.
pub(crate) fn remove_if_there(path: &Path) {
    let _ = fs::remove_file(path);
}

/// The error of a file step on `path`.
pub(crate) fn io_at(path: &Path) -> impl FnOnce(io::Error) -> StorageError + '_ {
    move |source| StorageError::BackupIo {
        path: path.to_path_buf(),
        source,
    }
}

/// `now` for the file system's clock; the earliest time when it is out of `SystemTime`'s range (no temp file is that
/// old, so nothing is removed).
fn system_time(now: &ZonedDateTime) -> SystemTime {
    SystemTime::try_from(now.timestamp()).unwrap_or(SystemTime::UNIX_EPOCH)
}

#[cfg(test)]
mod tests;
