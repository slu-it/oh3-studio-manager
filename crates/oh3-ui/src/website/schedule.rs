//! When the public calendars are due (ADR 0026, "When it generates"): pure timing on the wall clock, with no thread or
//! clock of its own.

use std::time::Duration;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

/// The website thread's timer: at start, `quiet` after the last change, at a new Berlin date and on "Jetzt erzeugen",
/// one `Due` out at a time.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Schedule {
    quiet: SignedDuration,
    answer_timeout: SignedDuration,
    /// The Berlin date of the last `Due`; `None` before the first and after an answer that never came.
    last_date: Option<Date>,
    /// When the change not covered by a `Due` yet makes one due: `quiet` after the last change.
    soon: Option<Timestamp>,
    /// "Jetzt erzeugen" was asked and no `Due` has gone out for it yet.
    manual: bool,
    /// The `Due` that is out, while its answer has not come.
    waiting: Option<Waiting>,
}

/// A `Due` that went out: when, and whether "Jetzt erzeugen" asked for it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Waiting {
    since: Timestamp,
    manual: bool,
}

impl Schedule {
    /// The timer of a session: due at once.
    pub(super) fn new(quiet: Duration, answer_timeout: Duration) -> Self {
        Self {
            quiet: signed(quiet),
            answer_timeout: signed(answer_timeout),
            last_date: None,
            soon: None,
            manual: false,
            waiting: None,
        }
    }

    /// Calendar data changed at `now`: due `quiet` later, unless another change comes first.
    pub(super) fn changed(&mut self, now: &ZonedDateTime) {
        self.soon = Some(plus(now.timestamp(), self.quiet));
    }

    /// "Jetzt erzeugen": due at once, and the `Due` is a manual one.
    pub(super) fn asked_now(&mut self) {
        self.manual = true;
    }

    /// Whether a `Due` goes out at `now`: if so, its date (the Berlin date of `now`), and the timer waits for its answer.
    /// An answer not come within the answer timeout is given up first: the calendars were not written, so they are due
    /// at once, and manual if the `Due` given up was.
    pub(super) fn take_due(&mut self, now: &ZonedDateTime) -> Option<Date> {
        self.look(now.timestamp());
        if self.waiting.is_some() || !self.is_due(now) {
            return None;
        }
        // The `Due` covers every change and the "Jetzt erzeugen" before it: the data is read after it.
        self.waiting = Some(Waiting {
            since: now.timestamp(),
            manual: std::mem::take(&mut self.manual),
        });
        self.soon = None;
        self.last_date = Some(now.date());
        Some(now.date())
    }

    /// The answer to the `Due` that is out came; whether that `Due` was a manual one (`false` when none was out).
    pub(super) fn answered(&mut self) -> bool {
        self.waiting.take().is_some_and(|waiting| waiting.manual)
    }

    /// How long the thread may wait at `now` before it looks again: zero when due, else until the next due time or,
    /// while a `Due` is out, until its answer is given up; at most `tick`.
    pub(super) fn wait(&self, now: &ZonedDateTime, tick: Duration) -> Duration {
        let next = match self.waiting {
            Some(waiting) => Some(plus(waiting.since, self.answer_timeout)),
            None if self.is_due(now) => return Duration::ZERO,
            None => self.soon,
        };
        next.map_or(tick, |next| {
            // A negative duration, a time that is past, gives zero.
            Duration::try_from(now.timestamp().duration_until(next)).map_or(Duration::ZERO, |until| until.min(tick))
        })
    }

    /// Whether the files lag behind a change at exit: a change waits for its quiet time, or a `Due` is out whose
    /// answer has not come (ADR 0027, "At exit").
    pub(super) fn pending(&self) -> bool {
        self.soon.is_some() || self.waiting.is_some()
    }

    /// Whether a `Due` is due at `now`, leaving aside one that is out.
    fn is_due(&self, now: &ZonedDateTime) -> bool {
        self.manual || self.soon.is_some_and(|soon| soon <= now.timestamp()) || self.last_date != Some(now.date())
    }

    /// Brings the due time and the answer timeout to at most `quiet` and the timeout from `now` (a clock set back must
    /// not put them further away), and gives up an answer whose timeout has passed: due at once, manual if the `Due`
    /// given up was.
    fn look(&mut self, now: Timestamp) {
        if let Some(soon) = &mut self.soon {
            *soon = (*soon).min(plus(now, self.quiet));
        }
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        waiting.since = waiting.since.min(now);
        if plus(waiting.since, self.answer_timeout) <= now {
            tracing::warn!(since = %waiting.since, "no answer to the public calendars' due; asking again");
            // The calendars were not written: asking again is the same request, manual if "Jetzt erzeugen" made it.
            self.manual |= waiting.manual;
            self.waiting = None;
            self.last_date = None;
        }
    }
}

/// `duration` as a signed one, at most the longest there is.
pub(super) fn signed(duration: Duration) -> SignedDuration {
    SignedDuration::try_from(duration).unwrap_or(SignedDuration::MAX)
}

/// `at` plus `duration`, at most the latest time there is.
pub(super) fn plus(at: Timestamp, duration: SignedDuration) -> Timestamp {
    at.saturating_add(duration).unwrap_or(Timestamp::MAX)
}

#[cfg(test)]
mod tests;
