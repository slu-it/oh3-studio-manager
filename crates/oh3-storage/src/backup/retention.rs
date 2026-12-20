//! Finding, pruning and cleaning backups in a folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::name::{BackupKind, BackupName};

/// The backups of `kind` in `folder` (regular files whose names parse as that kind), unsorted.
///
/// # Errors
/// The folder cannot be read.
pub(crate) fn backups_in(folder: &Path, kind: BackupKind) -> io::Result<Vec<(BackupName, PathBuf)>> {
    Ok(list(folder)?
        .into_iter()
        .filter(|(name, _)| name.kind() == kind)
        .collect())
}

/// Every backup of any kind in `folder`: regular files (not directories, not symlinks) whose names parse.
fn list(folder: &Path) -> io::Result<Vec<(BackupName, PathBuf)>> {
    let mut found = Vec::new();
    for (file_name, path) in regular_files(folder)? {
        if let Some(name) = BackupName::parse(&file_name) {
            found.push((name, path));
        }
    }
    Ok(found)
}

/// The regular files in `folder` with UTF-8 names; a symlink is not a regular file.
fn regular_files(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path();
        // An entry that vanished since the listing (a cloud folder changes under us) is not a file to look at.
        if fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_file()) {
            files.push((file_name, path));
        }
    }
    Ok(files)
}

/// What a prune deleted and what it could not delete (it tries every file; one failure does not stop the rest).
#[derive(Debug, Default)]
pub struct Pruned {
    /// The files deleted.
    pub deleted: Vec<PathBuf>,
    /// The files that could not be deleted, with the reason.
    pub failed: Vec<(PathBuf, io::Error)>,
}

/// Retention after `just_written` was written into `folder`.
///
/// The file just written is found by its file name. A kind without a limit returns `Ok` without reading the folder.
///
/// # Errors
/// The folder cannot be read (only for a kind with a limit).
pub(crate) fn prune(folder: &Path, just_written: &BackupName) -> io::Result<Pruned> {
    let mut pruned = Pruned::default();
    let Some(keep) = just_written.kind().keep() else {
        return Ok(pruned);
    };
    let mut others: Vec<(BackupName, PathBuf)> = backups_in(folder, just_written.kind())?
        .into_iter()
        .filter(|(name, _)| name.file_name() != just_written.file_name())
        .collect();
    // Newest first; the written file takes one place of the limit whatever its own age.
    others.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in others.into_iter().skip(keep.saturating_sub(1)) {
        match fs::remove_file(&path) {
            Ok(()) => pruned.deleted.push(path),
            Err(error) => pruned.failed.push((path, error)),
        }
    }
    Ok(pruned)
}

/// The newest backup of any kind in `folder`.
///
/// # Errors
/// The folder cannot be read.
pub fn newest(folder: &Path) -> io::Result<Option<(BackupName, PathBuf)>> {
    Ok(list(folder)?.into_iter().max_by(|a, b| a.0.cmp(&b.0)))
}

/// Deletes this app's temp files in `folder` more than `older_than` before `now` (a modification time after `now`
/// is not stale); returns the deleted paths.
///
/// # Errors
/// The folder cannot be read.
pub(crate) fn remove_stale_temps(folder: &Path, now: SystemTime, older_than: Duration) -> io::Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    for (file_name, path) in regular_files(folder)? {
        if BackupName::parse_temp(&file_name).is_none() {
            continue;
        }
        let stale = fs::symlink_metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > older_than);
        // A temp file that cannot be deleted now is found again by the next call.
        if stale && fs::remove_file(&path).is_ok() {
            removed.push(path);
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests;
