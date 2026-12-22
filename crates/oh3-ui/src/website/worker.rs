//! The thread's side: the loop that owns the clock and the timer, making the calendars from the store's answer
//! (ADR 0026): the rule, the days, the files; and uploading them with the upload map, the retry and the stop
//! (ADR 0027).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use egui::Color32;
use oh3_core::StudioId;
use oh3_website::StudioCalendar;

use oh3_upload::UploadMap;

use super::retry::Retry;
use super::schedule::Schedule;
use super::{Clock, ExitWork, UPLOAD_TIMEOUT, UploadConfig, Uploader, WebsiteCommand, WebsiteEvent};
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
    pub(super) uploader: Uploader,
    /// How long after a failed upload that trying again can help it is tried again.
    pub(super) retry: Duration,
}

/// The thread's ends of the channels: the commands it takes, the events it sends and its answer to the exit.
pub(super) struct Channels {
    pub(super) commands: mpsc::Receiver<WebsiteCommand>,
    pub(super) events: mpsc::Sender<WebsiteEvent>,
    pub(super) exits: mpsc::Sender<ExitWork>,
}

/// The upload's state in the thread: the configuration, the bytes that went up this session and the retry.
struct Uploads {
    config: Option<UploadConfig>,
    map: UploadMap,
    retry: Retry,
}

impl Uploads {
    /// A new configuration: everything goes up next time, and a retry or stop ends.
    fn set(&mut self, config: Option<UploadConfig>) {
        self.config = config;
        self.map.clear();
        self.retry.reset();
    }

    /// Uploads with `deadline` if a configuration is set and no failure stopped the uploads; the event says how it
    /// went, and the retry follows from it. `manual`: whether "Jetzt erzeugen" asked for the run.
    fn upload(&mut self, setup: &Setup, manual: bool, deadline: Instant) -> Option<WebsiteEvent> {
        let config = self.config.as_ref().filter(|_| !self.retry.stopped())?;
        let result = (setup.uploader)(config, &setup.folder, &mut self.map, deadline);
        let at = (setup.clock)();
        Some(match result {
            Ok(report) => {
                self.retry.succeeded();
                WebsiteEvent::Uploaded {
                    at,
                    uploaded: report.uploaded,
                    removed: report.removed,
                    manual,
                }
            }
            Err(error) => {
                self.retry.failed(&at, error.retries());
                WebsiteEvent::UploadFailed { at, error, manual }
            }
        })
    }
}

/// The thread's loop: wakes at least once a tick, sends a `Due` when the calendars are due and executes the commands,
/// until the handle closes the channel (the commands queued before are executed first).
pub(super) fn run(setup: &Setup, channels: &Channels, notify: &dyn Fn()) {
    let emit = |event| {
        // The handle holds the receiver until it has joined the thread.
        let _ = channels.events.send(event);
        notify();
    };
    let mut schedule = Schedule::new(setup.quiet, setup.answer_timeout);
    let mut uploads = Uploads {
        config: None,
        map: UploadMap::new(),
        retry: Retry::new(setup.retry),
    };
    loop {
        let now = (setup.clock)();
        if let Some(today) = schedule.take_due(&now) {
            emit(WebsiteEvent::Due(today));
        }
        if uploads.retry.take_due(&now)
            && let Some(event) = uploads.upload(setup, false, Instant::now() + UPLOAD_TIMEOUT)
        {
            emit(event);
        }
        let wait = schedule
            .wait(&now, setup.tick)
            .min(uploads.retry.wait(&now, setup.tick));
        match channels.commands.recv_timeout(wait) {
            Ok(WebsiteCommand::Changed) => schedule.changed(&(setup.clock)()),
            Ok(WebsiteCommand::Now) => schedule.asked_now(),
            Ok(WebsiteCommand::Answer(answer)) => {
                let manual = schedule.answered();
                write_and_upload(
                    setup,
                    &mut uploads,
                    answer,
                    manual,
                    Instant::now() + UPLOAD_TIMEOUT,
                    &emit,
                );
            }
            Ok(WebsiteCommand::SetUpload(config)) => uploads.set(config),
            Ok(WebsiteCommand::Exit { deadline }) => {
                finish(setup, &schedule, &mut uploads, channels, deadline, &emit);
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Writes the calendars from the store's answer and, once written, uploads them with `deadline`.
fn write_and_upload(
    setup: &Setup,
    uploads: &mut Uploads,
    answer: Result<PublicCalendarData, Failure>,
    manual: bool,
    deadline: Instant,
    emit: &dyn Fn(WebsiteEvent),
) {
    let event = generate(&setup.folder, answer, manual, &setup.clock);
    let written = matches!(event, WebsiteEvent::Done { .. });
    emit(event);
    if written && let Some(event) = uploads.upload(setup, manual, deadline) {
        emit(event);
    }
}

/// The exit (ADR 0027, "At exit"): tells the app what is left and does it by `deadline`. A change left: writes the
/// files from the data the app hands over and uploads them; with no data (the app has no store, or no answer in time),
/// only a failed upload is tried again. Only a failed upload left: tries it again.
fn finish(
    setup: &Setup,
    schedule: &Schedule,
    uploads: &mut Uploads,
    channels: &Channels,
    deadline: Instant,
    emit: &dyn Fn(WebsiteEvent),
) {
    let work = if schedule.pending() {
        ExitWork::Data((setup.clock)().date())
    } else if uploads.retry.pending() {
        ExitWork::UploadOnly
    } else {
        ExitWork::Nothing
    };
    // The handle waits for this answer.
    let _ = channels.exits.send(work);
    let answer = match work {
        ExitWork::Nothing => return,
        ExitWork::UploadOnly => None,
        ExitWork::Data(_) => match channels
            .commands
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            Ok(WebsiteCommand::Answer(answer)) => Some(answer),
            // The budget is over: the app no longer waits.
            Err(mpsc::RecvTimeoutError::Timeout) => return,
            // The handle closed the channel without data: there is none.
            Ok(_) | Err(mpsc::RecvTimeoutError::Disconnected) => None,
        },
    };
    match answer {
        Some(answer) => write_and_upload(setup, uploads, answer, false, deadline, emit),
        None if uploads.retry.pending() => {
            if let Some(event) = uploads.upload(setup, false, deadline) {
                emit(event);
            }
        }
        None => {}
    }
}

/// Every studio's calendar from the store's data, in the studios' order: the rule's items
/// ([`oh3_core::availability()`]) split into Berlin days ([`oh3_core::item_days()`]) with the rest days closed
/// ([`oh3_core::close_rest_days()`]), the entries of the `.ics` files ([`oh3_core::studio_entries()`]), the studio's
/// light fill and the mark on it ([`fill()`], [`contrast_mark()`]) as its colours.
pub(super) fn calendars(data: &PublicCalendarData) -> Vec<StudioCalendar> {
    let ids: Vec<StudioId> = data.studios.iter().map(|studio| studio.id).collect();
    let items = oh3_core::availability(
        &data.entries,
        &data.statuses,
        &data.types,
        &ids,
        data.planning,
        data.first,
        data.last,
    );
    let entries = oh3_core::studio_entries(&data.entries, &data.statuses, &data.types, &ids, data.first, data.last);
    // Both answer one row per studio in the order it was given: the names and colours follow the same order.
    items
        .into_iter()
        .zip(entries)
        .zip(&data.studios)
        .map(|(((studio, items), (_, entries)), named)| {
            let light = fill(named.color, false);
            let mut days = oh3_core::item_days(&items, data.first, data.last);
            oh3_core::close_rest_days(&mut days, data.planning.rest_days, data.first, data.last);
            StudioCalendar {
                studio,
                name: named.name.as_str().to_owned(),
                color: hex(light),
                text: hex(contrast_mark(light)),
                days,
                entries,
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
    match oh3_website::write_calendars(
        folder,
        data.first,
        data.last,
        data.planning.rest_days,
        &calendars(&data),
    ) {
        Ok(written) => WebsiteEvent::Done { at: clock(), written },
        Err(error) => WebsiteEvent::Failed {
            detail: error.to_string(),
            manual,
        },
    }
}

#[cfg(test)]
mod tests;
