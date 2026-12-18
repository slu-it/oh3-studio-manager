//! What Save does, how the end follows the start, and which entries the draft overlaps: the sheet's rules without
//! its widgets.

use std::borrow::Cow;

use jiff::civil::Date;
use oh3_core::{
    Booking, CalendarEntry, CustomerId, DraftErrors, EntryDraft, EntryId, EntryLink, NewEntry, Quarter, TimeRange,
    overlapping,
};
use rust_i18n::t;

use super::Form;
use crate::app::directory::Directory;
use crate::calendar::{block, format};

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// The draft is not valid or refused; Save is disabled.
    Invalid,
    /// Editing, and nothing changed: close without a command.
    Unchanged,
    /// Save this entry: add it, or replace the one being edited.
    Send(Box<NewEntry>),
}

/// The outcome of saving the draft that checked to `checked`, as an edit of `editing` (`unchanged`: the draft is what
/// the sheet opened with) or as a new entry. `refused` (it would be an upcoming entry of a deleted customer) makes it
/// invalid.
pub(super) fn outcome(
    editing: Option<EntryId>,
    checked: Result<NewEntry, DraftErrors>,
    refused: bool,
    unchanged: bool,
) -> Outcome {
    let Ok(new) = checked else {
        return Outcome::Invalid;
    };
    if refused {
        Outcome::Invalid
    } else if editing.is_some() && unchanged {
        Outcome::Unchanged
    } else {
        Outcome::Send(Box::new(new))
    }
}

/// The end after the start moved from `start` to `moved`: the duration stays, capped at 24:00. An end that was not
/// after the start stays where it is.
pub(super) fn end_after_moving_start(start: Quarter, end: Quarter, moved: Quarter) -> Quarter {
    if end.index() <= start.index() {
        return end;
    }
    let duration = end.index() - start.index();
    Quarter::new(moved.index().saturating_add(duration)).unwrap_or(Quarter::END_OF_DAY)
}

/// The entries of the draft's studio sharing time with it (`kept`, the stored time, instead of the draft's), leaving
/// out `editing` and those of cancelled bookings, also on such a booking's page; none while the draft has no studio or no
/// valid time.
pub(super) fn overlaps<'a>(
    editing: Option<EntryId>,
    draft: &EntryDraft,
    kept: Option<TimeRange>,
    entries: &'a [CalendarEntry],
    directory: &Directory,
) -> Vec<&'a CalendarEntry> {
    let time = kept.map_or_else(|| draft.time(), Ok);
    let (Some(studio), Ok(time)) = (draft.studio, time) else {
        return Vec::new();
    };
    let mut found = overlapping(&time, studio, editing, entries);
    found.retain(|entry| directory.shows(entry.link, None));
    found
}

/// "10:00–12:00 Title" for the warning: the entry's part of `day`; its main text, else "Entry".
pub(super) fn overlap_line(entry: &CalendarEntry, day: Date, directory: &Directory) -> String {
    let (start, end) = oh3_core::clip_to_day(&entry.time, day).unwrap_or((0, 0));
    let text = block::main_text(entry.details.title(), entry.link, directory).unwrap_or_else(|| t!("calendar.entry"));
    format!("{} {text}", format::time_span(start, end))
}

/// The placeholder of an empty title: what the entry shows without one, as [`block::main_text`] gives it: its booking's
/// title, else the name of the customer it is for (`name` gives a customer's shown name, `None` for an unknown one).
/// `booking` is the booking of `link`, if the sheet knows it. No placeholder for a standalone entry without a customer.
pub(super) fn title_hint(
    link: EntryLink,
    booking: Option<&Booking>,
    name: impl Fn(CustomerId) -> Option<String>,
) -> Option<String> {
    let of_booking = || {
        booking
            .map(|booking| booking.details.title())
            .filter(|title| !title.is_empty())
    };
    let customer = match link {
        EntryLink::Standalone(customer) => customer,
        EntryLink::Booking(_) => booking.map(|booking| booking.customer),
    };
    of_booking().map(str::to_owned).or_else(|| name(customer?))
}

/// What Delete asks the dialogs to confirm: the entry as it was when the sheet opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::dialogs) struct DeleteRequest {
    pub(in crate::dialogs) id: EntryId,
    /// The title, else the customer's name, else the time range.
    pub(in crate::dialogs) label: String,
    pub(in crate::dialogs) date: Date,
}

impl Form {
    pub(super) fn delete_request(&self, id: EntryId, directory: &Directory) -> DeleteRequest {
        let initial = &self.initial;
        let label = block::main_text(&initial.details.title, initial.link, directory).map_or_else(
            || format::time_span(initial.start.minutes(), initial.end.minutes()),
            Cow::into_owned,
        );
        DeleteRequest {
            id,
            label,
            date: self.initial.date,
        }
    }
}
