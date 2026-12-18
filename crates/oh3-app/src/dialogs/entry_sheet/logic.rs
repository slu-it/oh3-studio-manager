//! What Save does, how the end follows the start, and which entries the draft overlaps: the sheet's rules without
//! its widgets.

use std::borrow::Cow;
use std::collections::HashSet;

use jiff::civil::Date;
use oh3_core::{
    Booking, Busy, CalendarEntry, CustomerId, DraftErrors, EntryConflicts, EntryDraft, EntryId, EntryLink, NewEntry,
    Quarter, TimeRange, busy_entries, draft_conflicts, overlapping,
};
use rust_i18n::t;

use super::Form;
use crate::app::directory::Directory;
use crate::calendar::staffing_marks::shown_on;
use crate::calendar::{block, format};
use crate::dialogs::Known;
use crate::dialogs::sheet_frame::WarningLine;
use crate::names::studio_name;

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

/// The lines of the staffing warning (ADR 0018): the other entries the draft shares staffing trouble with, overlaps first,
/// then those whose break it cuts or that cut its own; none when the draft's type needs nobody, the people working are not
/// known, its time is not valid or its day is before today. The draft takes the place of `editing` (a new entry has none)
/// among every studio's entries that keep someone busy, at `kept`, the stored time, instead of its own where there is one.
pub(super) fn staffing_lines(
    editing: Option<EntryId>,
    draft: &EntryDraft,
    kept: Option<TimeRange>,
    known: &Known<'_>,
) -> Vec<WarningLine> {
    let flagged = draft
        .kind
        .is_some_and(|kind| known.entry_types.iter().any(|t| t.id == kind && t.needs_person));
    let time = kept.map_or_else(|| draft.time(), Ok);
    let (Some(people), Ok(time), true) = (known.people_working, time, flagged) else {
        return Vec::new();
    };
    if !shown_on(draft.date, known.today) {
        return Vec::new();
    }
    // As the calendar does: a cancelled booking's entries keep nobody busy.
    let cancelled: HashSet<EntryId> = known
        .entries
        .iter()
        .filter(|entry| !known.directory.shows(entry.link, None))
        .map(|entry| entry.id)
        .collect();
    let mut busy = busy_entries(known.entries, known.entry_types);
    busy.retain(|entry| !cancelled.contains(&entry.id));
    // A new entry has no id yet: a fresh one is in no list, so nothing is taken out for it.
    let own = Busy {
        id: editing.unwrap_or_else(EntryId::new),
        time,
    };
    let conflicts = draft_conflicts(own, &busy, people);
    partners(&conflicts, known.entries)
        .into_iter()
        .map(|(entry, overlaps)| staffing_line(entry, overlaps, draft.date, known))
        .collect()
}

/// The partners in `conflicts` among `entries` (one not there is left out) with whether they overlap the draft: the
/// overlaps first, then the others, each by start, then id. A partner in more than one group is listed once, as an overlap
/// if it is one.
fn partners<'a>(conflicts: &EntryConflicts, entries: &'a [CalendarEntry]) -> Vec<(&'a CalendarEntry, bool)> {
    let find = |id: &EntryId| entries.iter().find(|entry| entry.id == *id);
    let mut found: Vec<(&CalendarEntry, bool)> = conflicts
        .overlap_partners
        .iter()
        .filter_map(find)
        .map(|entry| (entry, true))
        .collect();
    let mut others: Vec<&CalendarEntry> = conflicts
        .starts_too_close
        .iter()
        .chain(&conflicts.ends_too_close)
        .filter(|id| !conflicts.overlap_partners.contains(id))
        .filter_map(find)
        .collect();
    others.sort_by_key(|entry| (entry.time.start(), entry.id));
    others.dedup_by_key(|entry| entry.id);
    found.extend(others.into_iter().map(|entry| (entry, false)));
    found
}

/// "12:00–14:00 Hochzeit Müller, Studio B – überschneidet sich" / "… – keine 15 Min. Pause": the partner's part of the
/// draft's day `day` (else of the day it starts on, with that day's short date in front), its main text, else "Entry", and
/// its studio.
fn staffing_line(entry: &CalendarEntry, overlaps: bool, day: Date, known: &Known<'_>) -> WarningLine {
    let own = if oh3_core::clip_to_day(&entry.time, day).is_some() {
        day
    } else {
        oh3_core::local(entry.time.start()).0
    };
    let (start, end) = oh3_core::clip_to_day(&entry.time, own).unwrap_or((0, 0));
    let span = format::time_span(start, end);
    let when = if own == day {
        span
    } else {
        format!("{} {span}", format::day_header(own))
    };
    let text =
        block::main_text(entry.details.title(), entry.link, known.directory).unwrap_or_else(|| t!("calendar.entry"));
    let studio = studio_name(known.studios, entry.studio);
    let line = format!("{when} {text}, {studio}");
    WarningLine::plain(
        if overlaps {
            t!("entry.staffing_overlaps", line = line)
        } else {
            t!("entry.staffing_no_break", line = line)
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

#[cfg(test)]
mod tests {
    use super::super::tests::{DAY, entry, new_draft, quarter};
    use super::*;
    use crate::test_support::{booked, coloured, kind, type_id};
    use jiff::civil::date;
    use oh3_core::{BookingId, BookingStatus, PeopleWorking, StudioColor, TypePattern};
    use rstest::rstest;

    /// The app's lists as the staffing warning reads them: studios A and B, type 1 needing a person, type 2 not; one
    /// person works.
    struct World {
        entries: Vec<CalendarEntry>,
        directory: Directory,
        people: Option<PeopleWorking>,
        today: Date,
    }

    impl World {
        fn new(entries: Vec<CalendarEntry>) -> Self {
            Self {
                entries,
                directory: Directory::default(),
                people: PeopleWorking::new(1),
                today: DAY,
            }
        }

        /// The shown lines of the warning for `draft` (a new entry unless `editing`) with `kept` as the stored time.
        fn lines(&self, editing: Option<EntryId>, draft: &EntryDraft, kept: Option<TimeRange>) -> Vec<String> {
            rust_i18n::set_locale("de");
            let studios = [
                coloured(1, "A", StudioColor::Blue),
                coloured(2, "B", StudioColor::Orange),
            ];
            let mut flagged = kind(1, "Event", TypePattern::Plain);
            flagged.needs_person = true;
            let types = [flagged, kind(2, "Frei", TypePattern::Plain)];
            let known = Known {
                studios: &studios,
                entry_types: &types,
                entries: &self.entries,
                directory: &self.directory,
                customer_upcoming: None,
                today: self.today,
                people_working: self.people,
                now: "2026-12-14T12:00:00Z".parse().unwrap(),
            };
            staffing_lines(editing, draft, kept, &known)
                .into_iter()
                .map(|line| {
                    assert_eq!(line.shown, line.spoken);
                    line.shown
                })
                .collect()
        }
    }

    /// Entry `n` of studio `studio` with the flagged type, from `start` to `end`, titled `title`.
    fn staffed(n: u128, studio: u128, (start, end): (&str, &str), title: &str) -> CalendarEntry {
        CalendarEntry {
            kind: Some(type_id(1)),
            ..entry(n, studio, start, end, title)
        }
    }

    /// The new entry's draft (12:00 to 13:00 on [`DAY`]) with the type `kind`.
    fn draft_of(kind: Option<u128>) -> EntryDraft {
        EntryDraft {
            kind: kind.map(type_id),
            ..new_draft()
        }
    }

    fn eid(n: u128) -> EntryId {
        EntryId(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn a_flagged_draft_overlapping_a_flagged_entry_gets_its_line() {
        let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);

        let lines = world.lines(None, &draft_of(Some(1)), None);

        assert_eq!(lines, ["12:30–13:30 Eins, A – überschneidet sich"]);
    }

    #[rstest]
    #[case::flagged(Some(1), 1)]
    #[case::unflagged(Some(2), 0)]
    #[case::untyped(None, 0)]
    #[case::unknown_type(Some(9), 0)]
    fn only_a_draft_of_a_type_that_needs_a_person_warns(#[case] kind: Option<u128>, #[case] count: usize) {
        let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);

        assert_eq!(world.lines(None, &draft_of(kind), None).len(), count);
    }

    #[test]
    fn nothing_warns_while_the_people_working_are_unknown() {
        let mut world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
        world.people = None;

        assert_eq!(world.lines(None, &draft_of(Some(1)), None), Vec::<String>::new());
    }

    #[test]
    fn nothing_warns_while_the_draft_time_is_not_valid() {
        let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
        let draft = EntryDraft {
            end: quarter(11, 0),
            ..draft_of(Some(1))
        };

        assert_eq!(world.lines(None, &draft, None), Vec::<String>::new());
    }

    #[rstest]
    #[case::yesterday(date(2026, 12, 15), 0)]
    #[case::today(DAY, 1)]
    fn a_draft_on_a_day_before_today_does_not_warn(#[case] today: Date, #[case] count: usize) {
        let mut world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
        world.today = today;

        assert_eq!(world.lines(None, &draft_of(Some(1)), None).len(), count);
    }

    #[rstest]
    #[case::new_entry(None, 1)]
    #[case::the_edited_entry_itself(Some(10), 0)]
    fn the_edited_entry_is_never_its_own_partner(#[case] editing: Option<u128>, #[case] count: usize) {
        let world = World::new(vec![staffed(10, 1, ("12:00", "13:00"), "Eins")]);

        let lines = world.lines(editing.map(eid), &draft_of(Some(1)), None);

        assert_eq!(lines.len(), count, "{lines:?}");
    }

    #[rstest]
    #[case::stored_time_overlaps(("14:00", "15:00"), 1)]
    #[case::the_drafts_time_is_not_the_one_kept(("12:00", "13:00"), 0)]
    fn a_kept_time_stands_in_for_the_drafts(#[case] partner: (&str, &str), #[case] count: usize) {
        let world = World::new(vec![staffed(11, 1, partner, "Eins")]);
        let kept = entry(10, 1, "14:00", "15:00", "").time;

        let lines = world.lines(Some(eid(10)), &draft_of(Some(1)), Some(kept));

        assert_eq!(lines.len(), count, "{lines:?}");
    }

    #[test]
    fn a_partner_of_another_studio_is_named_with_its_studio() {
        let world = World::new(vec![staffed(10, 2, ("12:30", "13:30"), "Zwei")]);

        let lines = world.lines(None, &draft_of(Some(1)), None);

        assert_eq!(lines, ["12:30–13:30 Zwei, B – überschneidet sich"]);
    }

    #[test]
    fn overlaps_come_first_then_the_short_breaks_each_by_start() {
        let world = World::new(vec![
            staffed(13, 1, ("13:00", "14:00"), "Danach"),
            staffed(12, 1, ("12:30", "12:45"), "Spaet"),
            staffed(11, 1, ("12:00", "12:30"), "Frueh"),
            staffed(14, 1, ("11:00", "12:00"), "Davor"),
        ]);

        let lines = world.lines(None, &draft_of(Some(1)), None);

        assert_eq!(
            lines,
            [
                "12:00–12:30 Frueh, A – überschneidet sich",
                "12:30–12:45 Spaet, A – überschneidet sich",
                "11:00–12:00 Davor, A – keine 15 Min. Pause",
                "13:00–14:00 Danach, A – keine 15 Min. Pause",
            ]
        );
    }

    #[test]
    fn a_partner_in_both_groups_is_listed_once_as_an_overlap() {
        let entries = [staffed(10, 1, ("12:00", "13:00"), "Eins")];
        let conflicts = EntryConflicts {
            overlap_partners: vec![eid(10)],
            ends_too_close: vec![eid(10)],
            starts_too_close: vec![eid(10)],
            ..EntryConflicts::default()
        };

        let partners = partners(&conflicts, &entries);

        assert_eq!(
            partners
                .iter()
                .map(|(entry, overlaps)| (entry.id, *overlaps))
                .collect::<Vec<_>>(),
            [(eid(10), true)]
        );
    }

    #[test]
    fn the_short_breaks_are_one_list_by_start_then_id_whichever_side_they_are_on() {
        let entries = [
            staffed(21, 1, ("13:00", "14:00"), "B"),
            staffed(20, 1, ("13:00", "14:00"), "A"),
            staffed(22, 1, ("11:00", "12:00"), "C"),
        ];
        let conflicts = EntryConflicts {
            ends_too_close: vec![eid(21), eid(20)],
            starts_too_close: vec![eid(22)],
            ..EntryConflicts::default()
        };

        let ids: Vec<_> = partners(&conflicts, &entries)
            .iter()
            .map(|(entry, _)| entry.id)
            .collect();

        assert_eq!(ids, [eid(22), eid(20), eid(21)]);
    }

    #[test]
    fn a_partner_on_both_sides_of_the_break_is_listed_once() {
        let entries = [staffed(20, 1, ("13:00", "14:00"), "A")];
        let conflicts = EntryConflicts {
            ends_too_close: vec![eid(20)],
            starts_too_close: vec![eid(20)],
            ..EntryConflicts::default()
        };

        let found = partners(&conflicts, &entries);

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(!found[0].1);
    }

    #[rstest]
    #[case::the_next_day(DAY.tomorrow().unwrap(), ("00:00", "01:00"), "Di 15.12. 00:00–01:00 Fruehstueck, A – keine 15 Min. Pause")]
    fn a_partner_on_another_day_has_its_date_in_front(
        #[case] day: Date,
        #[case] partner: (&str, &str),
        #[case] line: &str,
    ) {
        let mut early = staffed(10, 1, partner, "Fruehstueck");
        early.time = {
            let (from, to) = partner;
            let at = |text: &str| {
                let (hour, minute) = text.split_once(':').unwrap();
                oh3_core::at(day, quarter(hour.parse().unwrap(), minute.parse().unwrap()))
            };
            TimeRange::new(at(from), at(to)).unwrap()
        };
        let world = World::new(vec![early]);
        let draft = EntryDraft {
            start: quarter(23, 0),
            end: Quarter::END_OF_DAY,
            ..draft_of(Some(1))
        };

        assert_eq!(world.lines(None, &draft, None), [line]);
    }

    #[test]
    fn a_partner_running_over_midnight_shows_its_part_on_the_drafts_day_without_a_date() {
        let mut night = staffed(10, 1, ("23:00", "23:45"), "Nacht");
        night.time = TimeRange::new(
            oh3_core::at(DAY.yesterday().unwrap(), quarter(23, 0)),
            oh3_core::at(DAY, quarter(0, 30)),
        )
        .unwrap();
        let world = World::new(vec![night]);
        let draft = EntryDraft {
            start: quarter(0, 0),
            end: quarter(1, 0),
            ..draft_of(Some(1))
        };

        assert_eq!(
            world.lines(None, &draft, None),
            ["00:00–00:30 Nacht, A – überschneidet sich"]
        );
    }

    #[test]
    fn an_entry_without_a_title_is_named_entry() {
        let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "")]);

        assert_eq!(
            world.lines(None, &draft_of(Some(1)), None),
            ["12:30–13:30 Termin, A – überschneidet sich"]
        );
    }

    #[rstest]
    #[case::cancelled(BookingStatus::Cancelled, 0)]
    #[case::requested(BookingStatus::Requested, 1)]
    fn an_entry_of_a_cancelled_booking_keeps_nobody_busy(#[case] status: BookingStatus, #[case] count: usize) {
        let mut partner = staffed(10, 1, ("12:30", "13:30"), "Eins");
        partner.link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
        let mut world = World::new(vec![partner]);
        world
            .directory
            .replace_bookings(vec![booked(5, 1, DAY, status, "", "")]);

        assert_eq!(world.lines(None, &draft_of(Some(1)), None).len(), count);
    }

    #[test]
    fn a_partner_of_a_studio_not_in_the_list_is_named_with_the_placeholder() {
        // The studio list has no studio 3.
        let world = World::new(vec![staffed(10, 3, ("12:30", "13:30"), "Eins")]);

        let lines = world.lines(None, &draft_of(Some(1)), None);

        assert_eq!(lines, ["12:30–13:30 Eins, – – überschneidet sich"]);
    }
}
