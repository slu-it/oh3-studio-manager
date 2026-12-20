//! The restore on the backup thread (ADR 0024, Restore): the app hands over its [`Store`], the thread stages the picked
//! file, closes the store, writes the pre-restore backup, closes its own connection, swaps the file in and starts a new
//! store on it, or on the old data when a step fails.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use oh3_storage::{
    BACKUP_DIR_NAME, BackupKind, BackupTarget, DATABASE_FILE_NAME, Database, StagedRestore, StorageError,
    stage_restore, swap_in,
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
        // The store first: dropping it joins the storage worker, which finishes the writes still queued, so the
        // pre-restore backup holds every one of them. The backup connection stays open for that backup.
        drop(store);
        let now = (self.setup.clock)();
        let (pre_restore, pre_restore_path) = match self.backup(BackupKind::PreRestore, &now) {
            Ok(written) => written,
            Err(detail) => {
                discard(staged.path());
                let reopened = self.start_store();
                let database = data_dir.join(DATABASE_FILE_NAME);
                return answer(detail, reopened, database, |store, detail| RestoreOutcome::Refused {
                    store,
                    detail,
                });
            }
        };
        // Then the backup connection, the last one, so `-wal` and `-shm` go and the swap is not refused for them.
        self.close_source();
        if let Err(error) = swap(&data_dir, staged) {
            let reopened = self.start_store();
            return answer(error.to_string(), reopened, pre_restore_path, |store, detail| {
                RestoreOutcome::Failed {
                    store,
                    detail,
                    put_back: false,
                }
            });
        }
        match self.start_store() {
            Ok(store) => RestoreOutcome::Done {
                store,
                restored: file_name(picked),
                pre_restore,
            },
            Err(error) => {
                let put_back = self.put_back(&pre_restore_path);
                answer(error.to_string(), put_back, pre_restore_path, |store, detail| {
                    RestoreOutcome::Failed {
                        store,
                        detail,
                        put_back: true,
                    }
                })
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

/// The answer to a restore that failed with `detail` after the store was closed: `reopened`, the store started again
/// on the old data, answered by `with`, or `Lost` naming `old_data`, where the old data is, when that did not open.
fn answer(
    detail: String,
    reopened: Result<Store, StorageError>,
    old_data: PathBuf,
    with: fn(Store, String) -> RestoreOutcome,
) -> RestoreOutcome {
    match reopened {
        Ok(store) => with(store, detail),
        Err(second) => RestoreOutcome::Lost {
            detail: format!("{detail}; the old data did not open again: {second}"),
            pre_restore: old_data,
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
