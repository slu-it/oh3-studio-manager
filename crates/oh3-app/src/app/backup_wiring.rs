//! The app's side of the backup thread: what it reports, what the pages ask of it, and the end (ADR 0024).

use oh3_ui::backup::{BackupCommand, BackupEvent, Backups, ExitOutcome};
use oh3_ui::settings::BackupSettings;

use super::{OH3App, State};

/// How long the exit waits for the exit backup.
pub(super) const EXIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// What an app is started with for the backups: the thread's handle (none without a database) and the Backup tab's state.
#[derive(Debug)]
pub(super) struct BackupParts {
    pub(super) backups: Option<oh3_ui::backup::Backups>,
    pub(super) tab: crate::pages::backup::BackupTabState,
}

impl BackupParts {
    /// The backup thread on the database in `data_dir`, and a tab for that folder.
    pub(super) fn started(
        data_dir: std::path::PathBuf,
        settings: &BackupSettings,
        notify: impl Fn() + Send + 'static,
    ) -> Self {
        Self {
            backups: Some(Backups::start(data_dir.clone(), settings.clone(), notify)),
            tab: crate::pages::backup::BackupTabState::real(data_dir),
        }
    }

    /// No thread, and a tab on no data folder: the app that could not open its database.
    pub(super) fn without_database() -> Self {
        Self {
            backups: None,
            tab: crate::pages::backup::BackupTabState::real(std::path::PathBuf::new()),
        }
    }

    /// No thread and an inert tab: for app tests that do not look at the backups.
    #[cfg(test)]
    pub(super) fn inert() -> Self {
        Self {
            backups: None,
            tab: crate::pages::backup::BackupTabState::inert(),
        }
    }
}

impl OH3App {
    /// Takes in what the backup thread reported since the last frame.
    pub(super) fn apply_backup_events(&mut self) {
        let Some(backups) = &self.backups else {
            return;
        };
        let at = (self.clock)();
        let events = backups.try_events();
        let gone = backups.gone();
        // A thread that could not be spawned says why and ends in the same frame.
        let explained = events
            .iter()
            .any(|event| matches!(event, BackupEvent::Failed { kind: None, .. }));
        for event in events {
            match event {
                BackupEvent::Restored(outcome) => self.restore_answered(outcome),
                event => {
                    if let Some(failure) = self.backup_status.apply(event, at) {
                        tracing::warn!(?failure, "backup failed");
                        self.last_error = Some(failure);
                    }
                }
            }
        }
        if gone {
            // A thread that ended without answering still holds the store.
            self.restore_cut_off();
        }
        if gone && let Some(failure) = self.backup_status.thread_gone(at, explained) {
            tracing::warn!(?failure, "backup thread gone");
            self.last_error = Some(failure);
        }
    }

    /// Stores the folder and interval the user picked and tells the backup thread, if they differ from the ones kept.
    pub(crate) fn set_backup_settings(&mut self, new: BackupSettings) {
        if new == self.backup_settings {
            return;
        }
        self.backup_settings = new.clone();
        self.send_backup(BackupCommand::SetSettings(new));
    }

    /// Asks for a backup now.
    pub(crate) fn backup_now(&mut self) {
        self.send_backup(BackupCommand::Now);
    }

    /// Queues `command` for the backup thread; without one (no database) it is dropped. A thread that has ended is
    /// found by the next frame's [`OH3App::apply_backup_events`].
    fn send_backup(&self, command: BackupCommand) {
        if let Some(backups) = &self.backups {
            backups.send(command);
        }
    }

    /// Applies what a page asked of the backups this frame: the settings it picked and a backup now.
    pub(super) fn apply_backup_request(&mut self, (settings, now): (Option<BackupSettings>, bool)) {
        if let Some(settings) = settings {
            self.set_backup_settings(settings);
        }
        if now {
            self.backup_now();
        }
    }

    /// The end of the app: the storage worker finishes its queued writes, then the backup thread writes the exit
    /// backup and closes the database last.
    pub(super) fn finish_backups(&mut self) {
        // The storage worker ends first, after the writes it still has queued: the exit backup must hold the last one.
        // The placeholder is never shown; the app is being dropped.
        drop(std::mem::replace(
            &mut self.state,
            State::Failed(super::startup_error::StartupError::Storage(
                oh3_storage::StorageError::NoDataDir,
            )),
        ));
        let Some(backups) = self.backups.take() else {
            return;
        };
        // Last: the backup connection is the last one to close, so that `-wal` and `-shm` go. `notify` runs on the
        // backup thread meanwhile, which is why this is called from `Drop` only, never while a frame holds the context.
        match backups.finish_with_exit(EXIT_TIMEOUT) {
            ExitOutcome::Done(path) => tracing::info!(path = %path.display(), "exit backup written"),
            outcome => tracing::warn!(?outcome, "no exit backup written"),
        }
    }

    /// A ready app on `store` with the backup thread `backups`: tests pass [`oh3_ui::backup::Backups::fake`].
    #[cfg(test)]
    pub(crate) fn with_backups(store: oh3_ui::store::Store, backups: oh3_ui::backup::Backups) -> Self {
        let mut app = Self::with_store(store);
        app.backups = Some(backups);
        app
    }
}
