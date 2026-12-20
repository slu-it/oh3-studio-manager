//! The mirror run and the connection test's write check over any [`Remote`] (ADR 0027, "What is uploaded").

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::time::Instant;

use oh3_website::is_generated;

use crate::plan::plan;
use crate::{
    EntryKind, Remote, RemoteEntry, RemoteError, RemoteErrorKind, Report, TestOutcome, UploadError, UploadMap,
};

/// The largest local file that goes up: the generated files are far smaller (about 300 KB together).
const LOCAL_LIMIT: u64 = 8 * 1024 * 1024;

/// The file the connection test writes and removes.
const TEST_FILE: &str = ".oh3-test.tmp";

/// A remote folder as the user wrote it: absolute or relative to the login folder, its levels without empty ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    absolute: bool,
    parts: Vec<String>,
}

impl Folder {
    /// Empty text (or only spaces) is the login folder; a `/` at the end and empty levels (`a//b`) are dropped; `.`
    /// and `..` stay as given.
    pub(crate) fn parse(text: &str) -> Self {
        if text.trim().is_empty() {
            return Self {
                absolute: false,
                parts: Vec::new(),
            };
        }
        Self {
            absolute: text.starts_with('/'),
            parts: text
                .split('/')
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    /// The remote path of `name` in the folder; a bare name in the login folder.
    pub(crate) fn file(&self, name: &str) -> String {
        match (self.parts.is_empty(), self.absolute) {
            (true, true) => format!("/{name}"),
            (true, false) => name.to_string(),
            (false, _) => format!("{}/{name}", self.prefix(self.parts.len())),
        }
    }

    /// The paths of the folder's levels from the top, the folder itself last; none for the login folder and `/`.
    pub(crate) fn levels(&self) -> Vec<String> {
        (1..=self.parts.len()).map(|count| self.prefix(count)).collect()
    }

    /// The folder's own path: `.` for the login folder.
    pub(crate) fn path(&self) -> String {
        match (self.parts.is_empty(), self.absolute) {
            (true, true) => "/".to_string(),
            (true, false) => ".".to_string(),
            (false, _) => self.prefix(self.parts.len()),
        }
    }

    /// The path of the first `count` levels.
    fn prefix(&self, count: usize) -> String {
        let joined = self.parts[..count].join("/");
        if self.absolute { format!("/{joined}") } else { joined }
    }
}

/// Mirrors the generated files of `local_dir` into `folder` on `remote`: makes the folder's missing levels, lists it,
/// uploads every file whose bytes differ from `map` or that the listing lacks (each as `.<name>.tmp`, then renamed
/// over `<name>`; `map` notes each one that went up), then removes the stale generated files and our leftover temp
/// files (the plan's rules; one already gone is not counted). A symlink, folder or other entry with the name of a file
/// going up, or of its temp file, stops the run before that file is written.
/// Before each remote call, a `now()` that is not before `deadline` stops the run with [`UploadError::Timeout`].
///
/// # Errors
/// The first error stops the run: a local file cannot be read or is larger than 8 MiB, the deadline passed, or a
/// remote call failed. `map` keeps what went up before it.
pub fn run(
    remote: &mut dyn Remote,
    folder: &str,
    local_dir: &Path,
    map: &mut UploadMap,
    deadline: Instant,
    now: &dyn Fn() -> Instant,
) -> Result<Report, UploadError> {
    let local = read_local(local_dir)?;
    let folder = Folder::parse(folder);
    let expired = || now() >= deadline;
    let mut session = Session {
        remote,
        expired: &expired,
    };
    session.make_folder(&folder)?;
    let path = folder.path();
    let listing = session.folder_step(&path, |remote| remote.list(&path))?;
    let plan = plan(&local, &listing, map);
    for &(name, bytes) in &plan.uploads {
        only_files_in_the_way(&listing, name)?;
        session.upload(&folder, name, bytes)?;
        map.record(name, bytes);
    }
    let mut removed = 0;
    for &name in &plan.removals {
        removed += usize::from(session.file_step(name, |remote| remove_if_there(remote, &folder.file(name)))?);
    }
    Ok(Report {
        uploaded: plan.uploads.len(),
        removed,
    })
}

/// The connection test's check of `folder`: a missing folder is [`TestOutcome::FolderMissing`] and nothing is made;
/// else it lists the folder, then writes `.oh3-test.tmp` there and removes it again.
///
/// # Errors
/// A remote call fails, e.g. the write in a folder that is not writable (`Folder` with `PermissionDenied`); or the
/// listing has `.oh3-test.tmp` as anything but a regular file (a symlink, a folder): `File`, nothing is written.
pub fn test_folder(remote: &mut dyn Remote, folder: &str) -> Result<TestOutcome, UploadError> {
    let folder = Folder::parse(folder);
    let mut session = Session {
        remote,
        expired: &|| false,
    };
    let path = folder.path();
    if !folder.levels().is_empty() && !session.folder_step(&path, |remote| remote.exists_dir(&path))? {
        return Ok(TestOutcome::FolderMissing);
    }
    // Listed first: the server would write through a symlink of that name to wherever it points.
    let listing = session.folder_step(&path, |remote| remote.list(&path))?;
    only_files_in_the_way(&listing, TEST_FILE)?;
    let file = folder.file(TEST_FILE);
    session.folder_step(&path, |remote| remote.write(&file, &[]))?;
    session.folder_step(&path, |remote| remote.remove(&file))?;
    Ok(TestOutcome::Writable)
}

/// Refuses to upload `name` where the listing has `name` or its temp name as anything but a regular file: the server
/// would write through a symlink (to wherever it points) and cannot write onto a folder.
fn only_files_in_the_way(listing: &[RemoteEntry], name: &str) -> Result<(), UploadError> {
    let temp = format!(".{name}.tmp");
    let in_the_way = listing
        .iter()
        .find(|entry| (entry.name == name || entry.name == temp) && entry.kind != EntryKind::File);
    match in_the_way {
        Some(entry) => Err(UploadError::File {
            name: name.to_string(),
            source: RemoteError::new(
                RemoteErrorKind::Failure,
                format!("{} is not a regular file", entry.name),
            ),
        }),
        None => Ok(()),
    }
}

/// Removes the file at `path`; whether it was there (one already gone is no failure).
fn remove_if_there(remote: &mut dyn Remote, path: &str) -> Result<bool, RemoteError> {
    match remote.remove(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind == RemoteErrorKind::NoSuchFile => Ok(false),
        Err(error) => Err(error),
    }
}

/// The regular files of `local_dir` with a generated name, by name; symlinks and folders are skipped.
fn read_local(local_dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, UploadError> {
    let local_error = |path: &Path, source: io::Error| UploadError::Local {
        path: path.to_path_buf(),
        source,
    };
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(local_dir).map_err(|error| local_error(local_dir, error))? {
        let entry = entry.map_err(|error| local_error(local_dir, error))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !is_generated(name) || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.path();
        let bytes = read_limited(&path).map_err(|error| local_error(&path, error))?;
        files.insert(name.to_string(), bytes);
    }
    Ok(files)
}

/// The file's bytes, at most [`LOCAL_LIMIT`] of them.
fn read_limited(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(LOCAL_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LOCAL_LIMIT {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "larger than 8 MiB"));
    }
    Ok(bytes)
}

/// The remote with the run's deadline before each call and the errors mapped to the step they happened in.
struct Session<'a> {
    remote: &'a mut dyn Remote,
    expired: &'a dyn Fn() -> bool,
}

impl Session<'_> {
    /// Makes each missing level of `folder` from the top, after checking that it does not exist.
    fn make_folder(&mut self, folder: &Folder) -> Result<(), UploadError> {
        for level in folder.levels() {
            if !self.folder_step(&level, |remote| remote.exists_dir(&level))? {
                self.folder_step(&level, |remote| remote.mkdir(&level))?;
            }
        }
        Ok(())
    }

    /// Writes `bytes` as `.<name>.tmp` and renames it over `name`; without `posix-rename` the old file is removed
    /// first (a missing one is fine), then the plain rename follows.
    fn upload(&mut self, folder: &Folder, name: &str, bytes: &[u8]) -> Result<(), UploadError> {
        let temp = folder.file(&format!(".{name}.tmp"));
        let target = folder.file(name);
        self.file_step(name, |remote| remote.write(&temp, bytes))?;
        if self.file_step(name, |remote| remote.posix_rename(&temp, &target))? {
            return Ok(());
        }
        self.file_step(name, |remote| remove_if_there(remote, &target))?;
        self.file_step(name, |remote| remote.rename(&temp, &target))
    }

    /// A call on the folder at `path`: its errors are `Folder` errors.
    fn folder_step<T>(
        &mut self,
        path: &str,
        call: impl FnOnce(&mut dyn Remote) -> Result<T, RemoteError>,
    ) -> Result<T, UploadError> {
        self.call(call, |source| UploadError::Folder {
            path: path.to_string(),
            source,
        })
    }

    /// A call on the file `name`: its errors are `File` errors.
    fn file_step<T>(
        &mut self,
        name: &str,
        call: impl FnOnce(&mut dyn Remote) -> Result<T, RemoteError>,
    ) -> Result<T, UploadError> {
        self.call(call, |source| UploadError::File {
            name: name.to_string(),
            source,
        })
    }

    fn call<T>(
        &mut self,
        call: impl FnOnce(&mut dyn Remote) -> Result<T, RemoteError>,
        step_error: impl FnOnce(RemoteError) -> UploadError,
    ) -> Result<T, UploadError> {
        if (self.expired)() {
            return Err(UploadError::Timeout);
        }
        call(&mut *self.remote).map_err(|error| match error.kind {
            RemoteErrorKind::Timeout => UploadError::Timeout,
            RemoteErrorKind::Disconnected => UploadError::Unreachable { detail: error.detail },
            _ => step_error(error),
        })
    }
}

#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod test_folder_tests;
#[cfg(test)]
mod tests;
