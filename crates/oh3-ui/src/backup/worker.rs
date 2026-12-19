//! The thread's side: the loop that owns the [`BackupSource`], the clock and the interval timer (ADR 0024). The steps of
//! a restore are in `restore.rs`.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use jiff::ZonedDateTime;
use oh3_storage::{BackupKind, BackupName, BackupSource, BackupTarget, StorageError, Written, newest};

use super::schedule::Schedule;
use super::{BackupCommand, BackupEvent, Clock, Message, Notify, Write};
use crate::settings::BackupSettings;

/// What the thread starts with.
pub(super) struct Setup {
    pub(super) data_dir: PathBuf,
    pub(super) settings: BackupSettings,
    pub(super) clock: Clock,
    pub(super) tick: Duration,
    pub(super) write: Write,
}

/// The thread's loop: opens the database, sends the newest backup in the folder, then wakes at least once a tick,
/// writes the interval backup when it is due and executes the commands, until the exit or until the handle closes the
/// channel.
pub(super) fn run(
    setup: Setup,
    messages: &mpsc::Receiver<Message>,
    events: &mpsc::Sender<BackupEvent>,
    notify: &Notify,
) {
    let start = (setup.clock)();
    let mut worker = Worker {
        schedule: Schedule::new(start.timestamp(), setup.settings.interval),
        source: None,
        last_version: None,
        out: Out { events, notify },
        setup,
    };
    match BackupSource::open_in(&worker.setup.data_dir) {
        Ok(source) => worker.source = Some(source),
        Err(error) => worker.out.emit(BackupEvent::Failed {
            kind: None,
            detail: error.to_string(),
        }),
    }
    worker.send_latest();
    loop {
        let now = (worker.setup.clock)();
        if worker.schedule.take_due(now.timestamp()) {
            worker.interval_backup(&now);
        }
        match messages.recv_timeout(worker.schedule.wait(now.timestamp(), worker.setup.tick)) {
            Ok(Message::Command(command)) => worker.handle(command),
            Ok(Message::Restore { picked, store }) => {
                let outcome = worker.restore(&picked, store);
                worker.out.emit(BackupEvent::Restored(outcome));
            }
            Ok(Message::Exit(reply)) => return worker.exit(&reply),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Where the events go.
pub(super) struct Out<'a> {
    events: &'a mpsc::Sender<BackupEvent>,
    /// Also handed to the store a restore starts.
    pub(super) notify: &'a Notify,
}

impl Out<'_> {
    pub(super) fn emit(&self, event: BackupEvent) {
        // After a timed-out exit the handle may be gone; nobody waits for the event then.
        let _ = self.events.send(event);
        (self.notify)();
    }
}

/// What the loop works with.
pub(super) struct Worker<'a> {
    pub(super) setup: Setup,
    schedule: Schedule,
    /// The thread's own connection; `None` until it could be opened, and from a restore on until the next backup.
    pub(super) source: Option<BackupSource>,
    /// `data_version` at the last successful backup of any kind in this session; `None` before the first, and again
    /// once a restore closed the source (another connection counts on its own).
    pub(super) last_version: Option<i64>,
    pub(super) out: Out<'a>,
}

impl Worker<'_> {
    fn handle(&mut self, command: BackupCommand) {
        match command {
            BackupCommand::SetSettings(settings) => self.set_settings(settings),
            BackupCommand::Now => {
                let now = (self.setup.clock)();
                // The event tells the UI; nobody else waits for the outcome.
                let _ = self.backup(BackupKind::Manual, &now);
            }
        }
    }

    /// A changed interval counts from the last backup; a changed folder is answered with its newest backup.
    fn set_settings(&mut self, settings: BackupSettings) {
        let old = std::mem::replace(&mut self.setup.settings, settings);
        if self.setup.settings.interval != old.interval {
            let now = (self.setup.clock)();
            self.schedule
                .set_interval(self.setup.settings.interval, now.timestamp());
        }
        if self.setup.settings.folder != old.folder {
            self.send_latest();
        }
    }

    /// Sends the newest backup in the folder; a folder that cannot be read (a picked one that is missing, a default
    /// one not made yet) has none.
    fn send_latest(&self) {
        let target = self.setup.settings.target(&self.setup.data_dir);
        let latest = newest(target.path()).unwrap_or_else(|error| {
            if warns_about(&target, &error) {
                tracing::warn!(folder = %target.path().display(), %error, "cannot read the backup folder");
            }
            None
        });
        self.out.emit(BackupEvent::Latest(latest.map(|(name, _)| name)));
    }

    /// The interval backup that is due: skipped when nothing changed since the last backup of this session.
    fn interval_backup(&mut self, now: &ZonedDateTime) {
        match self.unchanged() {
            Ok(true) => self.out.emit(BackupEvent::Skipped),
            Ok(false) => {
                let _ = self.backup(BackupKind::Interval, now);
            }
            Err(error) => self.failed(BackupKind::Interval, &error),
        }
    }

    /// Whether `data_version` is the one of the last backup of this session; never before the first.
    fn unchanged(&mut self) -> Result<bool, StorageError> {
        let version = opened(&mut self.source, &self.setup.data_dir)?.data_version()?;
        Ok(self.last_version == Some(version))
    }

    /// Writes a backup of `kind`, always, and reports it: `Running`, then `Done` or `Failed`. Returns its name and file,
    /// or the technical text.
    pub(super) fn backup(&mut self, kind: BackupKind, now: &ZonedDateTime) -> Result<(BackupName, PathBuf), String> {
        match self.write(kind, now) {
            Ok(written) => {
                for (path, error) in &written.pruned.failed {
                    tracing::warn!(path = %path.display(), %error, "cannot delete an old backup");
                }
                self.out.emit(BackupEvent::Done {
                    name: written.name.clone(),
                    path: written.path.clone(),
                });
                Ok((written.name, written.path))
            }
            Err(error) => {
                self.failed(kind, &error);
                Err(error.to_string())
            }
        }
    }

    /// Opens the database if it is not open yet, writes the backup and remembers its `data_version` and time.
    fn write(&mut self, kind: BackupKind, now: &ZonedDateTime) -> Result<Written, StorageError> {
        let source = opened(&mut self.source, &self.setup.data_dir)?;
        let version = source.data_version()?;
        self.out.emit(BackupEvent::Running(kind));
        let target = self.setup.settings.target(&self.setup.data_dir);
        let written = (self.setup.write)(source, &target, kind, now)?;
        self.last_version = Some(version);
        self.schedule.backed_up(now.timestamp());
        Ok(written)
    }

    fn failed(&self, kind: BackupKind, error: &StorageError) {
        self.out.emit(BackupEvent::Failed {
            kind: Some(kind),
            detail: error.to_string(),
        });
    }

    /// Writes the exit backup and answers on `reply`. The thread ends when this returns: the connection closes, the
    /// last one, so its `-wal` and `-shm` go, and [`super::Backups::finish_with_exit`] joins the thread before the app
    /// exits (ADR 0024).
    fn exit(mut self, reply: &mpsc::Sender<Result<PathBuf, String>>) {
        let now = (self.setup.clock)();
        let outcome = self.backup(BackupKind::Exit, &now).map(|(_, path)| path);
        // After a timeout nobody waits for the answer.
        let _ = reply.send(outcome);
    }
}

/// Whether a folder that cannot be read for its newest backup is worth a warning. The first backup makes the default
/// folder: until then it is missing as it should be. A missing picked folder is worth one (a cloud drive not mounted),
/// and so is every other error.
fn warns_about(target: &BackupTarget, error: &std::io::Error) -> bool {
    let not_made_yet = matches!(target, BackupTarget::Default(_)) && error.kind() == std::io::ErrorKind::NotFound;
    !not_made_yet
}

/// The open source, opened now if it is not open yet.
fn opened<'a>(source: &'a mut Option<BackupSource>, data_dir: &Path) -> Result<&'a BackupSource, StorageError> {
    match source {
        Some(source) => Ok(source),
        None => Ok(source.insert(BackupSource::open_in(data_dir)?)),
    }
}

#[cfg(test)]
mod tests;
