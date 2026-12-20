//! The thread's side: the loop that owns the clock and the timer, and making the calendars from the store's answer
//! (ADR 0026): the rule, the days, the files.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use egui::Color32;
use oh3_core::StudioId;
use oh3_website::StudioCalendar;

use super::schedule::Schedule;
use super::{Clock, WebsiteCommand, WebsiteEvent};
use crate::store::{Failure, PublicCalendarData};
use crate::studio_colors::{contrast_mark, fill};

/// What the thread starts with.
pub(super) struct Setup {
    /// Where the files go.
    pub(super) folder: PathBuf,
    pub(super) clock: Clock,
    pub(super) tick: Duration,
    pub(super) quiet: Duration,
    pub(super) answer_timeout: Duration,
}

/// The thread's loop: wakes at least once a tick, sends a `Due` when the calendars are due and executes the commands,
/// until the handle closes the channel (the commands queued before are executed first).
pub(super) fn run(
    setup: &Setup,
    commands: &mpsc::Receiver<WebsiteCommand>,
    events: &mpsc::Sender<WebsiteEvent>,
    notify: &dyn Fn(),
) {
    let emit = |event| {
        // The handle holds the receiver until it has joined the thread.
        let _ = events.send(event);
        notify();
    };
    let mut schedule = Schedule::new(setup.quiet, setup.answer_timeout);
    loop {
        let now = (setup.clock)();
        if let Some(today) = schedule.take_due(&now) {
            emit(WebsiteEvent::Due(today));
        }
        match commands.recv_timeout(schedule.wait(&now, setup.tick)) {
            Ok(WebsiteCommand::Changed) => schedule.changed(&(setup.clock)()),
            Ok(WebsiteCommand::Now) => schedule.asked_now(),
            Ok(WebsiteCommand::Answer(answer)) => {
                let manual = schedule.answered();
                emit(generate(&setup.folder, answer, manual, &setup.clock));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Every studio's calendar from the store's data, in the studios' order: the rule's items
/// ([`oh3_core::availability()`], kept as `items`) split into Berlin days ([`oh3_core::item_days()`]), the studio's
/// light fill and the mark on it ([`fill()`], [`contrast_mark()`]) as its colours.
pub(super) fn calendars(data: &PublicCalendarData) -> Vec<StudioCalendar> {
    let ids: Vec<StudioId> = data.studios.iter().map(|studio| studio.id).collect();
    oh3_core::availability(
        &data.entries,
        &data.statuses,
        &data.types,
        &ids,
        data.planning,
        data.first,
        data.last,
    )
    .into_iter()
    // The rule answers one row per studio in the order it was given: the names and colours follow the same order.
    .zip(&data.studios)
    .map(|((studio, items), named)| {
        let light = fill(named.color, false);
        StudioCalendar {
            studio,
            name: named.name.as_str().to_owned(),
            color: hex(light),
            text: hex(contrast_mark(light)),
            days: oh3_core::item_days(&items, data.first, data.last),
            items,
        }
    })
    .collect()
}

/// `#rrggbb`, lowercase, of `color` (its alpha left out).
fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// Makes the calendars from the store's answer and writes them into `folder`: `Done` at the clock's time, or `Failed`
/// with the technical text. `manual`: whether "Jetzt erzeugen" asked for this run.
pub(super) fn generate(
    folder: &Path,
    answer: Result<PublicCalendarData, Failure>,
    manual: bool,
    clock: &Clock,
) -> WebsiteEvent {
    let data = match answer {
        Ok(data) => data,
        Err(failure) => {
            return WebsiteEvent::Failed {
                detail: failure.detail,
                manual,
            };
        }
    };
    match oh3_website::write_calendars(folder, data.first, data.last, &calendars(&data)) {
        Ok(written) => WebsiteEvent::Done { at: clock(), written },
        Err(error) => WebsiteEvent::Failed {
            detail: error.to_string(),
            manual,
        },
    }
}

#[cfg(test)]
mod tests;
