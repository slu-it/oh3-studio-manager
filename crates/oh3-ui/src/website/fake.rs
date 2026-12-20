//! The test hooks of the website thread's handle (ADR 0022): [`Website::fake`] with its [`FakeWebsiteThread`], and the
//! comparisons the tests need of the commands and events, which hold types that are neither `Clone` nor `PartialEq`.

use std::cell::Cell;
use std::sync::mpsc;
use std::time::Duration;

use super::{ExitWork, UploadConfig, Website, WebsiteCommand, WebsiteEvent};

impl Website {
    /// A handle without a thread, for view tests: the [`FakeWebsiteThread`] holds the other channel ends, so a test
    /// pushes events and reads the commands a view sent.
    pub fn fake() -> (Website, FakeWebsiteThread) {
        let (commands, received) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let (exit_tx, exits) = mpsc::channel();
        let website = Website {
            commands: Some(commands),
            events,
            exits,
            await_exit: FakeWebsiteThread::answer_exit,
            thread: None,
            gone: Cell::new(false),
        };
        (
            website,
            FakeWebsiteThread {
                commands: received,
                events: event_tx,
                exits: exit_tx,
            },
        )
    }
}

/// The thread's side of a [`Website::fake`].
// Behaves like the thread on the channel level because it holds the very channel ends `launch` hands the thread (same
// `mpsc::channel` calls, same `Website` fields): events reach `try_events`, commands arrive in order, and dropping it
// makes the handle gone. Checked by the fake tests in `website/tests.rs`, which use the same `Website` calls as the
// thread tests.
#[derive(Debug)]
pub struct FakeWebsiteThread {
    commands: mpsc::Receiver<WebsiteCommand>,
    events: mpsc::Sender<WebsiteEvent>,
    exits: mpsc::Sender<ExitWork>,
}

impl FakeWebsiteThread {
    /// The fake's answer to the exit: the one [`FakeWebsiteThread::answer_exit_with`] set, else nothing left, at once,
    /// so a test that drops an app on a fake does not wait for the budget.
    // The type of `AwaitExit`, which the thread's wait fills with its errors.
    #[allow(clippy::unnecessary_wraps)]
    fn answer_exit(exits: &mpsc::Receiver<ExitWork>, _: Duration) -> Result<ExitWork, mpsc::RecvTimeoutError> {
        Ok(exits.try_recv().unwrap_or(ExitWork::Nothing))
    }

    /// Answers the coming exit with `work`, as a thread with that left would.
    // A test hook: a panic fails the test, as `unwrap` in `#[cfg(test)]` code, which clippy does not see in this cfg.
    #[allow(clippy::unwrap_used, clippy::missing_panics_doc)]
    pub fn answer_exit_with(&self, work: ExitWork) {
        self.exits.send(work).unwrap();
    }

    /// Sends `event` as the thread would (without a notify: tests run the UI themselves).
    // A test hook: a panic fails the test, as `unwrap` in `#[cfg(test)]` code, which clippy does not see in this cfg.
    #[allow(clippy::unwrap_used, clippy::missing_panics_doc)]
    pub fn emit(&self, event: WebsiteEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub fn commands(&self) -> Vec<WebsiteCommand> {
        self.commands.try_iter().collect()
    }
}

/// Compares as the tests need: the password by its text.
impl PartialEq for UploadConfig {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target
            && self.password.expose() == other.password.expose()
            && self.trusted == other.trusted
    }
}

/// Compares as the tests need: the config as [`UploadConfig`]'s test comparison does.
impl PartialEq for WebsiteCommand {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Changed, Self::Changed) | (Self::Now, Self::Now) => true,
            (Self::Answer(a), Self::Answer(b)) => a == b,
            (Self::SetUpload(a), Self::SetUpload(b)) => a == b,
            (Self::Exit { deadline: a }, Self::Exit { deadline: b }) => a == b,
            _ => false,
        }
    }
}

/// Compares as the tests need: an upload error by its `Debug` text, which shows every field (it is neither `Clone`
/// nor `PartialEq`: it may hold an I/O error).
impl PartialEq for WebsiteEvent {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Due(a), Self::Due(b)) => a == b,
            (Self::Done { at, written }, Self::Done { at: a, written: w }) => at == a && written == w,
            (Self::Failed { detail, manual }, Self::Failed { detail: d, manual: m }) => detail == d && manual == m,
            (
                Self::Uploaded {
                    at,
                    uploaded,
                    removed,
                    manual,
                },
                Self::Uploaded {
                    at: a,
                    uploaded: u,
                    removed: r,
                    manual: m,
                },
            ) => at == a && uploaded == u && removed == r && manual == m,
            (
                Self::UploadFailed { at, error, manual },
                Self::UploadFailed {
                    at: a,
                    error: e,
                    manual: m,
                },
            ) => at == a && format!("{error:?}") == format!("{e:?}") && manual == m,
            _ => false,
        }
    }
}
