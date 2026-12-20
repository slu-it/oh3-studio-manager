//! The folder picker of the Backup tab: the dialog on a thread of its own, the check of what it returned, and the seam
//! tests replace (ADR 0024). Nothing here runs inside `ui()`.
//!
//! The picker thread is never joined: at exit the process ends and the OS closes a dialog left open.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use oh3_storage::{STAGING_DIR_NAME, default_backup_dir};

/// What the dialog is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PickRequest {
    /// A folder; the dialog opens in `start`.
    Folder { start: PathBuf },
    /// A file; the dialog opens in `start` and shows the files of `filter` (a name and the extensions).
    File {
        start: PathBuf,
        filter: (&'static str, &'static [&'static str]),
    },
}

/// The files a restore offers: SQLite databases, which is what a backup is.
pub(crate) const BACKUP_FILTER: (&str, &[&str]) = ("SQLite", &["sqlite3"]);

/// Shows a dialog for the request and returns what the user picked: `None` is a cancel, or no dialog available (the two
/// look the same). Called on the picker thread; tests pass a fake.
pub(crate) type Picker = Arc<dyn Fn(PickRequest) -> Option<PathBuf> + Send + Sync>;

/// The real dialog: rfd (`NSOpenPanel` on macOS, the XDG portal or zenity on Linux).
pub(crate) fn real_picker() -> Picker {
    Arc::new(|request| match request {
        PickRequest::Folder { start } => rfd::FileDialog::new().set_directory(start).pick_folder(),
        PickRequest::File {
            start,
            filter: (name, extensions),
        } => rfd::FileDialog::new()
            .set_directory(start)
            .add_filter(name, extensions)
            .pick_file(),
    })
}

/// Why a picked folder is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The path is not UTF-8: the settings file cannot store it.
    NotUtf8,
    /// The app's own staging folder, or a folder inside it.
    Staging,
}

/// What a finished pick came to: nothing picked, a picked folder checked, or refused.
pub(crate) type Picked = Option<Result<Option<PathBuf>, Refusal>>;

/// Checks the folder `picked` against the data folder `data_dir`: `Ok(None)` for the default folder (the setting is then
/// unset), `Ok(Some(path))` for another one. Whether it is writable is not checked: the next backup says.
pub(crate) fn check_pick(picked: &Path, data_dir: &Path) -> Result<Option<PathBuf>, Refusal> {
    if picked.to_str().is_none() {
        return Err(Refusal::NotUtf8);
    }
    let data = canonical(data_dir);
    let here = canonical(picked);
    if here.starts_with(data.join(STAGING_DIR_NAME)) {
        return Err(Refusal::Staging);
    }
    if here == default_backup_dir(&data) {
        return Ok(None);
    }
    Ok(Some(picked.to_owned()))
}

/// `path` with symlinks and `..` resolved (the dialog returns only folders that exist, so a `..` after a missing part
/// cannot come from it); a path that is not there is resolved by its parent, so that a folder not made
/// yet still compares with the ones that are.
fn canonical(path: &Path) -> PathBuf {
    if let Ok(found) = path.canonicalize() {
        return found;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => canonical(parent).join(name),
        _ => path.to_owned(),
    }
}

/// Where the dialog opens: the `current` folder, or the default one when there is none or it is gone; the default
/// one is created when missing (a failure is left to the dialog, which then opens somewhere of its own).
pub(crate) fn start_folder(current: Option<&Path>, default: &Path) -> PathBuf {
    if let Some(current) = current.filter(|current| current.is_dir()) {
        return current.to_owned();
    }
    if let Err(err) = std::fs::create_dir_all(default) {
        tracing::warn!(%err, folder = %default.display(), "the default backup folder could not be made");
    }
    default.to_owned()
}

/// The pick in progress and the dialog that does it.
pub(crate) struct PickerState {
    picker: Picker,
    pending: Option<Receiver<Picked>>,
    /// The open file dialog's answer: a file is not checked as a folder is, so it has a channel of its own.
    pending_file: Option<Receiver<Option<PathBuf>>>,
}

impl fmt::Debug for PickerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PickerState")
            .field("pending", &self.is_pending())
            .finish_non_exhaustive()
    }
}

impl PickerState {
    pub(crate) fn new(picker: Picker) -> Self {
        Self {
            picker,
            pending: None,
            pending_file: None,
        }
    }

    /// Whether a dialog is open.
    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some() || self.pending_file.is_some()
    }

    /// Opens a dialog for a folder on its own thread, unless one is open: it starts in `current` (or the default folder
    /// under `data_dir`), checks the answer and repaints.
    pub(crate) fn start_folder_pick(&mut self, ctx: &egui::Context, current: Option<PathBuf>, data_dir: PathBuf) {
        if self.is_pending() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let picker = Arc::clone(&self.picker);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("oh3-picker".to_owned())
            .spawn(move || {
                let default = default_backup_dir(&data_dir);
                let start = start_folder(current.as_deref(), &default);
                let answer = picker(PickRequest::Folder { start }).map(|path| check_pick(&path, &data_dir));
                // The page may be gone by now; nobody is left to tell.
                drop(sender.send(answer));
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => self.pending = Some(receiver),
            Err(err) => tracing::warn!(%err, "the picker thread could not be started"),
        }
    }

    /// Opens a dialog for a backup file on its own thread, unless one is open: it starts in `current` (or the default
    /// folder under `data_dir`) and repaints with the answer. The file is not checked here: the restore does that.
    pub(crate) fn start_file_pick(&mut self, ctx: &egui::Context, current: Option<PathBuf>, data_dir: PathBuf) {
        if self.is_pending() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let picker = Arc::clone(&self.picker);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("oh3-picker".to_owned())
            .spawn(move || {
                let default = default_backup_dir(&data_dir);
                let start = start_folder(current.as_deref(), &default);
                let answer = picker(PickRequest::File {
                    start,
                    filter: BACKUP_FILTER,
                });
                // The page may be gone by now; nobody is left to tell.
                drop(sender.send(answer));
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => self.pending_file = Some(receiver),
            Err(err) => tracing::warn!(%err, "the picker thread could not be started"),
        }
    }

    /// The finished file pick, once, if there is one; a cancel ends it and returns nothing.
    pub(crate) fn poll_file(&mut self) -> Option<PathBuf> {
        let received = self.pending_file.as_ref()?.try_recv();
        match received {
            Ok(picked) => {
                self.pending_file = None;
                picked
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.pending_file = None;
                None
            }
        }
    }

    /// The finished pick, once, if there is one. A cancel ends the pick and returns nothing, like a thread that is gone.
    pub(crate) fn poll(&mut self) -> Picked {
        let received = self.pending.as_ref()?.try_recv();
        match received {
            Ok(picked) => {
                self.pending = None;
                picked
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
