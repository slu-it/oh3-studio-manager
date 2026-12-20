//! When a failed upload is tried again, and when the uploads stop (ADR 0027, "Failures and retries"): pure timing on
//! the wall clock, beside the [`Schedule`](super::schedule::Schedule) of the calendars.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::schedule::{plus, signed};

/// The upload's retry and stop: after a failure that trying again can help, the upload alone is due `interval`
/// later; after one it cannot (a refused login, a key not trusted), the uploads stop until the next configuration.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Retry {
    interval: SignedDuration,
    /// When the upload alone is due again.
    next: Option<Timestamp>,
    /// A failure without retries stopped the uploads.
    stopped: bool,
}

impl Retry {
    /// Nothing failed yet.
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            interval: signed(interval),
            next: None,
            stopped: false,
        }
    }

    /// An upload failed at `now`: due again `interval` later if `retries`, else the uploads stop.
    pub(super) fn failed(&mut self, now: &ZonedDateTime, retries: bool) {
        self.next = retries.then(|| plus(now.timestamp(), self.interval));
        self.stopped = !retries;
    }

    /// An upload worked: nothing is due again.
    pub(super) fn succeeded(&mut self) {
        self.next = None;
    }

    /// A new configuration: no retry is due and the uploads no longer stop.
    pub(super) fn reset(&mut self) {
        self.next = None;
        self.stopped = false;
    }

    /// Whether a failure without retries stopped the uploads.
    pub(super) fn stopped(&self) -> bool {
        self.stopped
    }

    /// Whether a failed upload waits to be tried again.
    pub(super) fn pending(&self) -> bool {
        self.next.is_some()
    }

    /// Whether the upload alone is due at `now`; if so, it is no longer pending (the upload's result decides what
    /// follows). A clock set back first brings the retry to at most `interval` from `now`.
    pub(super) fn take_due(&mut self, now: &ZonedDateTime) -> bool {
        let now = now.timestamp();
        let Some(next) = &mut self.next else {
            return false;
        };
        *next = (*next).min(plus(now, self.interval));
        if *next > now {
            return false;
        }
        self.next = None;
        true
    }

    /// How long the thread may wait at `now` before the retry is due: until then, zero when it is past, at most
    /// `tick`; `tick` without one.
    pub(super) fn wait(&self, now: &ZonedDateTime, tick: Duration) -> Duration {
        self.next.map_or(tick, |next| {
            // A negative duration, a time that is past, gives zero.
            Duration::try_from(now.timestamp().duration_until(next)).map_or(Duration::ZERO, |until| until.min(tick))
        })
    }
}

#[cfg(test)]
mod tests;
