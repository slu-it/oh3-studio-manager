//! What the app knows of the backups: the state the backup tab will show and the rule for when a failure reaches the
//! banner (ADR 0024).

use jiff::Timestamp;
use oh3_storage::{BackupKind, BackupName};
use oh3_ui::backup::BackupEvent;
use oh3_ui::store::{Failure, FailureKind};

/// The detail of the failure shown when the backup thread has ended.
pub(super) const GONE_DETAIL: &str = "the backup thread is not running";

/// What happened last: one slot, whichever event came latest (a find only fills it while nothing newer is in it). A
/// failure with `kind` `None` is one that no backup caused: the source could not be opened, or the thread has ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LastBackup {
    /// The newest backup in the folder, found at start or after a folder change.
    Found(BackupName),
    /// A backup written in this session.
    Written(BackupName),
    /// An interval backup was due at this time, but nothing had changed.
    Unchanged(Timestamp),
    /// The data was replaced by the backup file of this name.
    Restored(String),
    /// A backup failed at `at`; `kind` is `None` when the database could not be opened at start.
    Failed {
        kind: Option<BackupKind>,
        detail: String,
        at: Timestamp,
    },
}

/// The state of the backups as the backup thread reported it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct BackupStatus {
    /// The kind being written now.
    pub(crate) running: Option<BackupKind>,
    /// The newest thing that happened.
    pub(crate) last: Option<LastBackup>,
    /// Whether the backups are in a run of failures: the last one failed.
    pub(crate) failing: bool,
    /// Whether the backup thread holds the store for a restore: no backup or second restore can be started meanwhile.
    pub(crate) restoring: bool,
    /// Whether the gone thread was reported already.
    pub(super) gone: bool,
}

impl BackupStatus {
    /// Takes in `event`, which arrived at `at`, and returns the failure the banner shows for it, if any.
    pub(crate) fn apply(&mut self, event: BackupEvent, at: Timestamp) -> Option<Failure> {
        match event {
            // Never over what happened in this session: a find is only the newest file the folder had.
            BackupEvent::Latest(newest) => {
                if matches!(self.last, None | Some(LastBackup::Found(_))) {
                    self.last = newest.map(LastBackup::Found);
                }
            }
            BackupEvent::Running(kind) => self.running = Some(kind),
            BackupEvent::Done { name, .. } => {
                self.running = None;
                self.last = Some(LastBackup::Written(name));
                self.failing = false;
            }
            BackupEvent::Skipped => {
                self.running = None;
                self.last = Some(LastBackup::Unchanged(at));
                self.failing = false;
            }
            BackupEvent::Failed { kind, detail } => {
                let banner = banner_for(self.failing, kind, &detail);
                self.running = None;
                self.failing = true;
                self.last = Some(LastBackup::Failed { kind, detail, at });
                return banner;
            }
            // The answer carries the store: the app takes it (`OH3App::restore_answered`) before the status sees it.
            BackupEvent::Restored(_) => {}
        }
        None
    }

    /// A restore of the backup file `restored` is done.
    pub(crate) fn restored(&mut self, restored: String) {
        self.last = Some(LastBackup::Restored(restored));
    }

    /// Records that the backup thread has ended, once; returns the failure for the banner the first time. `explained`
    /// is whether the thread said why in the events just taken in (it could not be spawned): then that failure stays.
    pub(crate) fn thread_gone(&mut self, at: Timestamp, explained: bool) -> Option<Failure> {
        if self.gone {
            return None;
        }
        self.gone = true;
        if explained {
            return None;
        }
        self.running = None;
        self.failing = true;
        self.last = Some(LastBackup::Failed {
            kind: None,
            detail: GONE_DETAIL.to_owned(),
            at,
        });
        Some(Failure::new(FailureKind::Backup, GONE_DETAIL))
    }
}

/// The banner for a failed backup of `kind`: the first failure of a run (`failing` is false) and every failed manual
/// backup, so that the click on "Back up now" is always answered. `None` is a backup the source of which could not
/// be opened: it counts like an interval backup.
pub(crate) fn banner_for(failing: bool, kind: Option<BackupKind>, detail: &str) -> Option<Failure> {
    (!failing || kind == Some(BackupKind::Manual)).then(|| Failure::new(FailureKind::Backup, detail))
}
