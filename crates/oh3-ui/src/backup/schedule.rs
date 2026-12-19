//! When the next interval backup is due (ADR 0024): pure timing on the wall clock, with no thread or clock of its own.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use oh3_core::BackupInterval;

/// The interval timer of one session.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Schedule {
    /// The interval; `None` is Off.
    every: Option<SignedDuration>,
    /// The last successful backup of any kind in this session, or the start.
    last: Timestamp,
    /// When the next interval backup is due; `None` while the interval is Off.
    due: Option<Timestamp>,
}

impl Schedule {
    /// The timer of a session started at `start`: the first backup is due one interval later.
    pub(super) fn new(start: Timestamp, interval: BackupInterval) -> Self {
        let every = every(interval);
        Self {
            every,
            last: start,
            due: every.map(|every| plus(start, every)),
        }
    }

    /// When the next interval backup is due; `None` while the interval is Off.
    #[cfg(test)]
    pub(super) fn due(&self) -> Option<Timestamp> {
        self.due
    }

    /// Whether an interval backup is due at `now`; if so, the next one is due one interval after this one, or one
    /// interval after `now` if that is not after `now`: missed slots are not caught up.
    pub(super) fn take_due(&mut self, now: Timestamp) -> bool {
        let (Some(every), Some(due)) = (self.every, self.due) else {
            return false;
        };
        // A clock set back must not leave the next backup further away than one interval.
        let due = due.min(plus(now, every));
        if due > now {
            self.due = Some(due);
            return false;
        }
        let next = plus(due, every);
        self.due = Some(if next > now { next } else { plus(now, every) });
        true
    }

    /// A backup of any kind was written at `at`.
    pub(super) fn backed_up(&mut self, at: Timestamp) {
        self.last = at;
    }

    /// The interval changed at `now`: the next backup is due one new interval after the last backup (or the start), or
    /// at `now` if that is past.
    pub(super) fn set_interval(&mut self, interval: BackupInterval, now: Timestamp) {
        self.every = every(interval);
        // Never before now, and never further away than one interval, even when the clock was set back.
        self.due = self
            .every
            .map(|every| plus(self.last, every).clamp(now, plus(now, every)));
    }

    /// How long the thread may wait at `now` before it looks again: until the due time, at most `tick`.
    pub(super) fn wait(&self, now: Timestamp, tick: Duration) -> Duration {
        self.due.map_or(tick, |due| {
            // A negative duration, a due time that is past, gives zero.
            Duration::try_from(now.duration_until(due)).map_or(Duration::ZERO, |until| until.min(tick))
        })
    }
}

/// The interval as a duration; `None` for Off.
fn every(interval: BackupInterval) -> Option<SignedDuration> {
    interval
        .minutes()
        .map(|minutes| SignedDuration::from_mins(i64::from(minutes)))
}

/// `at` plus `every`, at most the latest time there is.
fn plus(at: Timestamp, every: SignedDuration) -> Timestamp {
    at.saturating_add(every).unwrap_or(Timestamp::MAX)
}

#[cfg(test)]
mod tests;
