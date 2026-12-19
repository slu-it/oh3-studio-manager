//! The restore on the backup thread (ADR 0024, Restore): the app hands over its [`Store`], the thread stages the picked
//! file, writes the pre-restore backup, closes both connections, swaps the file in and starts a new store on it, or on
//! the old data when a step fails.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use oh3_storage::{
    BACKUP_DIR_NAME, BackupKind, BackupTarget, Database, StagedRestore, StorageError, stage_restore, swap_in,
};

use super::RestoreOutcome;
use super::worker::Worker;
use crate::store::Store;

impl Worker<'_> {
    /// Restores the backup `picked` in place of the database, with the app's `store` handed over, and returns the
    /// answer. The pre-restore backup sends its own `Running` and `Done` (or `Failed`) as any backup.
    pub(super) fn restore(&mut self, picked: &Path, store: Store) -> RestoreOutcome {
        let data_dir = self.setup.data_dir.clone();
        let staged = match stage_restore(&data_dir, picked) {
            Ok(staged) => staged,
            Err(error) => {
                return RestoreOutcome::Refused {
                    store,
                    detail: error.to_string(),
                };
            }
        };
        let now = (self.setup.clock)();
        let (pre_restore, pre_restore_path) = match self.backup(BackupKind::PreRestore, &now) {
            Ok(written) => written,
            Err(detail) => {
                discard(staged.path());
                return RestoreOutcome::Refused { store, detail };
            }
        };
        // The backup connection first, then the store: dropping it joins the storage worker, which finishes its queued
        // writes, and its read-write connection closes last, so `-wal` and `-shm` go.
        self.close_source();
        drop(store);
        if let Err(error) = swap(&data_dir, staged) {
            let reopened = self.start_store();
            return failed(&error, false, reopened, pre_restore_path);
        }
        match self.start_store() {
            Ok(store) => RestoreOutcome::Done {
                store,
                restored: file_name(picked),
                pre_restore,
            },
            Err(error) => {
                let put_back = self.put_back(&pre_restore_path);
                failed(&error, true, put_back, pre_restore_path)
            }
        }
    }

    /// Closes the backup connection. The next backup opens it again, on whatever file is the database then, and
    /// writes even when nothing changed: another connection's `data_version` counts on its own.
    fn close_source(&mut self) {
        self.source = None;
        self.last_version = None;
    }

    /// Opens the database file (migrating an older one after a pre-update backup) and starts a store on it with the
    /// thread's notify.
    fn start_store(&self) -> Result<Store, StorageError> {
        let data_dir = &self.setup.data_dir;
        let now = (self.setup.clock)();
        let db = Database::open_in_with_backup(data_dir, &pre_update_targets(self), &now)?;
        let notify = Arc::clone(self.out.notify);
        Ok(Store::start(db, move || notify()))
    }

    /// Puts the pre-restore backup back as the database and starts a store on it.
    fn put_back(&self, pre_restore: &Path) -> Result<Store, StorageError> {
        let staged = stage_restore(&self.setup.data_dir, pre_restore)?;
        swap(&self.setup.data_dir, staged)?;
        self.start_store()
    }
}

/// The answer to a restore that failed with `error` after the store was closed: `Failed` with the store `reopened` on
/// the old data, or `Lost` when that did not open either.
fn failed(
    error: &StorageError,
    put_back: bool,
    reopened: Result<Store, StorageError>,
    pre_restore: PathBuf,
) -> RestoreOutcome {
    match reopened {
        Ok(store) => RestoreOutcome::Failed {
            store,
            detail: error.to_string(),
            put_back,
        },
        Err(second) => RestoreOutcome::Lost {
            detail: format!("{error}; the old data did not open again: {second}"),
            pre_restore,
        },
    }
}

/// [`swap_in()`], which keeps the staged file when it changes nothing; it is removed then.
fn swap(data_dir: &Path, staged: StagedRestore) -> Result<(), StorageError> {
    let path = staged.path().to_path_buf();
    swap_in(data_dir, staged).inspect_err(|_| discard(&path))
}

/// Removes a staged file that will not be swapped in.
fn discard(staged: &Path) {
    if let Err(error) = std::fs::remove_file(staged) {
        tracing::warn!(path = %staged.display(), %error, "cannot remove the staged restore");
    }
}

/// Where a pre-update backup of the restored file goes: the configured folder, else the default one, as at start.
fn pre_update_targets(worker: &Worker<'_>) -> Vec<BackupTarget> {
    let data_dir = &worker.setup.data_dir;
    let mut targets = vec![
        worker.setup.settings.target(data_dir),
        BackupTarget::Default(data_dir.join(BACKUP_DIR_NAME)),
    ];
    // The default folder is tried once when it is the configured one.
    targets.dedup();
    targets
}

/// The picked file's name, as the answer names it.
fn file_name(picked: &Path) -> String {
    picked
        .file_name()
        .unwrap_or(picked.as_os_str())
        .to_string_lossy()
        .into_owned()
}
