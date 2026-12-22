//! What Save does, how the end follows the start, and which entries the draft overlaps: the sheet's rules without
//! its widgets.

use std::borrow::Cow;

use jiff::civil::Date;
use oh3_core::{
    Booking, Busy, CalendarEntry, Counted, CustomerId, DraftErrors, EntryConflicts, EntryDraft, EntryId, EntryLink,
    NewEntry, Planning, Quarter, StaffingRole, TimeRange, draft_conflicts, overlapping,
};
use rust_i18n::t;

use super::Form;
use crate::Known;
use crate::sheet_frame::WarningLine;
use oh3_calendar::{block, staffed_of};
use oh3_ui::directory::Directory;
use oh3_ui::format;
use oh3_ui::names::studio_name;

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

/// "10:00–12:00 Title" for the warning: the entry's part of `day` (else of the day it starts on, with that day's short date
/// in front); its main text, else "Entry".
pub(super) fn overlap_line(entry: &CalendarEntry, day: Date, directory: &Directory) -> String {
    let text = block::main_text(entry.details.title(), entry.link, directory).unwrap_or_else(|| t!("calendar.entry"));
    format!("{} {text}", part_span(entry, day))
}

/// The time of `entry` as the warnings give it: its part of `day`; one that has none there shows its start's day with the
/// short date in front ("Di 15.12. 00:00–01:00").
fn part_span(entry: &CalendarEntry, day: Date) -> String {
    let own = if oh3_core::clip_to_day(&entry.time, day).is_some() {
        day
    } else {
        oh3_core::local(entry.time.start()).0
    };
    let (start, end) = oh3_core::clip_to_day(&entry.time, own).unwrap_or((0, 0));
    let span = format::time_span(start, end);
    if own == day {
        span
    } else {
        format!("{} {span}", format::day_header(own))
    }
}

/// The lines of the staffing warning (ADR 0018, ADR 0023): the other entries the draft shares staffing trouble with,
/// overlaps first, then those that keep everybody busy while the draft needs somebody free, then those whose break it
/// cuts or that cut its own; none when the draft's type is a marker (it needs nobody), the planning (people working,
/// break) is not known, its time is not valid or its time ends at or before today's midnight. The draft takes the place
/// of `editing` (a new entry has none) among every studio's entries that keep someone busy or need somebody free, at
/// `kept`, the stored time, instead of its own where there is one, with its link's booking: right after an entry of its
/// own booking it needs no break, and while one of them is busy somebody is with its customer.
pub(super) fn staffing_lines(
    editing: Option<EntryId>,
    draft: &EntryDraft,
    kept: Option<TimeRange>,
    known: &Known<'_>,
) -> Vec<WarningLine> {
    let role = draft
        .kind
        .and_then(|kind| known.entry_types.iter().find(|t| t.id == kind))
        .map(|kind| kind.staffing);
    let counted = match role {
        Some(StaffingRole::Binds) => Counted::Bound,
        Some(StaffingRole::Marker) => return Vec::new(),
        Some(StaffingRole::NeedsFree) | None => Counted::Watched,
    };
    let time = kept.map_or_else(|| draft.time(), Ok);
    let (Some(planning), Ok(time)) = (known.planning, time) else {
        return Vec::new();
    };
    // The calendar marks the part of an entry on today or later: so does the sheet, by the last day the time touches.
    // An entry of a cancelled booking keeps nobody busy and needs nobody free, so it has nothing to warn of either.
    if oh3_core::day_range(known.today).start() >= time.end() || !known.directory.shows(draft.link, None) {
        return Vec::new();
    }
    let staffed = staffed_of(known.entries, known.entry_types, known.directory);
    // A new entry has no id yet: a fresh one is in no list, so nothing is taken out for it.
    let own = Busy {
        id: editing.unwrap_or_else(EntryId::new),
        time,
        booking: draft.link.booking(),
    };
    let conflicts = draft_conflicts(own, counted, &staffed, planning);
    partners(&conflicts, known.entries)
        .into_iter()
        .map(|(entry, kind)| staffing_line(entry, kind, draft.date, planning, known))
        .collect()
}

/// The lines of the rest day warning (ADR 0028): one for each weekday that is a rest day, from today on, on a day the
/// draft's time (`kept`, the stored time, instead of its own) covers part of, in date order. None while the planning is
/// not known or the time is not valid, nor for an entry of a cancelled booking.
pub(super) fn rest_day_lines(draft: &EntryDraft, kept: Option<TimeRange>, known: &Known<'_>) -> Vec<WarningLine> {
    let time = kept.map_or_else(|| draft.time(), Ok);
    let (Some(planning), Ok(time)) = (known.planning, time) else {
        return Vec::new();
    };
    if !known.directory.shows(draft.link, None) {
        return Vec::new();
    }
    let first = oh3_core::local(time.start()).0.max(known.today);
    std::iter::successors(Some(first), |day| day.tomorrow().ok())
        .take_while(|day| oh3_core::day_range(*day).start() < time.end())
        // Seven days in a row name every weekday once.
        .take(7)
        .filter(|day| planning.rest_days.applies(*day, known.today))
        .map(|day| {
            let weekday = format::weekday_long(day.weekday());
            WarningLine::plain(t!("entry.rest_day", day = weekday).into_owned())
        })
        .collect()
}

/// How a partner shares staffing trouble with the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shares {
    /// It runs while the draft does.
    Overlap,
    /// It keeps everybody busy while the draft, which needs somebody free, runs.
    NoOneFree,
    /// Its break is cut by the draft, or the draft's by it.
    TooClose,
}

/// The partners in `conflicts` among `entries` (one not there is left out) with how they share trouble with the draft:
/// the overlaps first, then those keeping everybody busy, then the others, each by start, then id. ([`EntryConflicts`]
/// holds no entry in two groups.)
pub(super) fn partners<'a>(
    conflicts: &EntryConflicts,
    entries: &'a [CalendarEntry],
) -> Vec<(&'a CalendarEntry, Shares)> {
    let find = |id: &EntryId| entries.iter().find(|entry| entry.id == *id);
    let group = |ids: &[EntryId], shares| -> Vec<(&'a CalendarEntry, Shares)> {
        ids.iter().filter_map(find).map(|entry| (entry, shares)).collect()
    };
    let mut found = group(&conflicts.overlap_partners, Shares::Overlap);
    found.extend(group(&conflicts.no_one_free_partners, Shares::NoOneFree));
    let mut others: Vec<&CalendarEntry> = conflicts
        .starts_too_close
        .iter()
        .chain(&conflicts.ends_too_close)
        .filter_map(find)
        .collect();
    others.sort_by_key(|entry| (entry.time.start(), entry.id));
    found.extend(others.into_iter().map(|entry| (entry, Shares::TooClose)));
    found
}

/// "12:00–14:00 Hochzeit Müller, Studio B" after "Überschneidung: " / "Niemand frei: " / "Keine 30 Min. Pause: ": the
/// partner's part of the draft's day `day` (else of the day it starts on, with that day's short date in front), its
/// main text, else "Entry", and its studio.
fn staffing_line(
    entry: &CalendarEntry,
    shares: Shares,
    day: Date,
    planning: Planning,
    known: &Known<'_>,
) -> WarningLine {
    let when = part_span(entry, day);
    let text =
        block::main_text(entry.details.title(), entry.link, known.directory).unwrap_or_else(|| t!("calendar.entry"));
    let studio = studio_name(known.studios, entry.studio);
    let line = format!("{when} {text}, {studio}");
    WarningLine::plain(
        match shares {
            Shares::Overlap => t!("entry.staffing_overlaps", line = line),
            Shares::NoOneFree => t!("entry.staffing_no_one_free", line = line),
            Shares::TooClose => t!(
                "entry.staffing_no_break",
                minutes = planning.break_length.minutes(),
                line = line
            ),
        }
        .into_owned(),
    )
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
pub(crate) struct DeleteRequest {
    pub(crate) id: EntryId,
    /// The title, else the customer's name, else the time range.
    pub(crate) label: String,
    pub(crate) date: Date,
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
