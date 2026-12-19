//! The app's side of the calendar: its state from the settings and the clock, the watch of the range it shows, the
//! entry sheet its actions open, the entries it moves, and the mode and zoom it leaves in the settings.

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BreakLength, CORE_HOURS, CalendarEntry, CalendarMode, EntryDraft, EntryId, EntryLink, HourSpan, MonthWeeks,
    NewEntry, Page, Quarter, StudioId, TimeRange, entry_upcoming_for,
};
use oh3_storage::StorageError;

use super::OH3App;
use oh3_calendar::{CalendarAction, CalendarOutput, Scope, State};
use oh3_ui::settings::{CalendarSettings, Settings};
use oh3_ui::store::{Failure, StoreCommand, Watch};

impl OH3App {
    /// This app on another clock (view tests); the calendar starts again on its today.
    #[cfg(test)]
    pub(crate) fn with_clock(mut self, clock: fn() -> Timestamp) -> Self {
        self.clock = clock;
        self.calendars = Calendars::new(self.settings, clock);
        self
    }

    /// The Overview's calendar.
    #[cfg(test)]
    pub(crate) fn calendar(&self) -> &State {
        &self.calendars.overview
    }

    /// The entries of the watched booking.
    #[cfg(test)]
    pub(crate) fn booking_entries(&self) -> &[CalendarEntry] {
        &self.booking_entries
    }

    /// The calendar of the page that is open: the studio pages' on a studio's page, else the Overview's.
    #[cfg(test)]
    pub(crate) fn shown_calendar(&self) -> &State {
        match self.navigation.page() {
            Page::Studio(_) => &self.calendars.studio,
            Page::Booking(_) => &self.calendars.booking,
            _ => &self.calendars.overview,
        }
    }

    /// The studio pages' calendar.
    #[cfg(test)]
    pub(crate) fn studio_calendar(&self) -> &State {
        &self.calendars.studio
    }

    /// The calendar of the bookings' pages.
    #[cfg(test)]
    pub(crate) fn booking_calendar(&self) -> &State {
        &self.calendars.booking
    }

    /// Opens `page` as a click in the sidebar would, without a pointer (view tests).
    #[cfg(test)]
    pub(crate) fn go(&mut self, page: Page) {
        self.navigation.go(page);
    }

    /// The open sheet and dialog (view tests open one).
    #[cfg(test)]
    pub(crate) fn dialogs_mut(&mut self) -> &mut oh3_sheets::Dialogs {
        &mut self.dialogs
    }

    /// Watches the range the calendar showed, if the page showed one, and the booking whose page it was, and does what the
    /// user asked of it. The date goes on between the Overview's calendar and the studio pages', never from or to the
    /// bookings' pages', and every calendar this frame did not draw is told it was hidden: coming back to its page scrolls
    /// to the top hour again and ends a press.
    pub(super) fn calendar_shown(&mut self, shown: Option<CalendarOutput>) {
        let Calendars {
            overview,
            studio,
            booking,
        } = &mut self.calendars;
        // The calendar says which one it was: the page may have led to another one in this frame.
        let scope = shown.map(|output| output.scope);
        match scope {
            Some(Scope::Combined) => studio.set_date(overview.date()),
            Some(Scope::Studio(_)) => overview.set_date(studio.date()),
            Some(Scope::Booking(_)) | None => {}
        }
        if !matches!(scope, Some(Scope::Combined)) {
            overview.hidden();
        }
        if !matches!(scope, Some(Scope::Studio(_))) {
            studio.hidden();
        }
        if !matches!(scope, Some(Scope::Booking(_))) {
            booking.hidden();
        }
        self.watch(Watch {
            calendar: shown.map(|output| with_breaks(output.range)).or(self.watch.calendar),
            booking: scope.and_then(Scope::booking),
            customer: match self.navigation.page() {
                Page::Customer(id) => Some(id),
                _ => None,
            },
            ..self.watch
        });
        if let Some(output) = shown
            && let Some(action) = output.action
        {
            self.calendar_action(action, output.scope);
        }
    }

    /// Watches the open entry sheet's day as well (its overlap warning needs the entries of it, and its staffing warning
    /// those a break before and after it), and stops when the sheet is closed.
    pub(super) fn watch_sheet_day(&mut self) {
        self.watch(Watch {
            sheet_day: self.dialogs.sheet_day().map(with_breaks),
            ..self.watch
        });
    }

    /// Opens the page of the booking the dialogs ask for: the one the user asked for in an entry's sheet, which has closed,
    /// or a new one just saved. Returns whether it did: the next frame draws the page, and the caller asks egui for it (the
    /// worker's answer that saved a booking asked for the frame it came in only).
    pub(super) fn open_booking(&mut self) -> bool {
        let asked = self.dialogs.take_booking_to_open();
        let Some(id) = asked.filter(|id| self.directory.booking(*id).is_some()) else {
            return false;
        };
        self.navigation.go(Page::Booking(id));
        true
    }

    /// Does what `action` on the calendar of `scope` asks for: opens the entry sheet for a new entry (without a place of its
    /// own, at the slot clicked or over the range dragged; on a booking's page, one for that booking) or for the edit of an
    /// entry the calendar shows; an entry dropped at another time is stored without a sheet.
    fn calendar_action(&mut self, action: CalendarAction, scope: Scope) {
        let (studio, (date, start), end) = match action {
            CalendarAction::NewEntry => (None, self.new_start(scope), None),
            CalendarAction::NewAt { studio, date, start } => (studio, (date, start), None),
            CalendarAction::NewRange {
                studio,
                date,
                start,
                end,
            } => (studio, (date, start), Some(end)),
            CalendarAction::Reschedule { id, time } => return self.reschedule(id, time),
            CalendarAction::OpenEntry(id) => {
                if let Some(entry) = self.shown_entry(id).cloned() {
                    self.dialogs.open_edit_entry(&entry);
                }
                return;
            }
        };
        let mut draft = EntryDraft::new_at(self.sheet_studio(studio, scope), date, start);
        draft.end = end.unwrap_or(draft.end);
        if let Some(booking) = scope.booking() {
            draft.link = EntryLink::Booking(booking);
        }
        self.dialogs.open_new_entry(draft);
    }

    /// Today, the Berlin date, by the app's clock.
    pub(super) fn today(&self) -> Date {
        oh3_core::local((self.clock)()).0
    }

    /// Where a new entry starts that was asked for without a place, on the calendar of `scope`: today at the next full
    /// hour; on the page of a booking of another day, on that day when the core hours begin.
    fn new_start(&self, scope: Scope) -> (Date, Quarter) {
        let (today, minutes) = oh3_core::local((self.clock)());
        let summary = scope.booking().and_then(|id| self.directory.booking(id));
        match summary.map(|summary| summary.booking.day) {
            Some(day) if day != today => (day, full_hour(CORE_HOURS.0)),
            _ => (today, next_full_hour(minutes)),
        }
    }

    /// The entry `id` as the calendars show it: from the watched ranges, or, as a cancelled booking's is only there, from
    /// the watched booking's entries.
    pub(super) fn shown_entry(&self, id: EntryId) -> Option<&CalendarEntry> {
        let mut shown = self.entries.iter().chain(&self.booking_entries);
        shown.find(|entry| entry.id == id)
    }

    /// Stores the entry `id` at `time` with nothing else changed, and shows it there at once; back where it was if there is
    /// no worker to store it. A time refused for its deleted customer is not sent: the entry stays where it is, and the
    /// banner says why.
    fn reschedule(&mut self, id: EntryId, time: TimeRange) {
        let Some(entry) = self.shown_entry(id).cloned() else {
            return;
        };
        let booking = self.directory.booking_of(entry.link);
        let upcoming_for = |time| entry_upcoming_for(entry.link, time, booking, self.today());
        let after = upcoming_for(&time);
        if let Some(id) = after.filter(|_| self.directory.refuses(upcoming_for(&entry.time), after)) {
            let refused = StorageError::UpcomingForDeletedCustomer { id };
            self.last_error = Some(Failure::save(&refused));
            return;
        }
        let update = NewEntry {
            studio: entry.studio,
            kind: entry.kind,
            time,
            link: entry.link,
            details: entry.details.clone(),
        };
        self.show_update(id, &update);
        if !self.send(StoreCommand::UpdateEntry(id, Box::new(update), self.today())) {
            self.show_entry(&entry);
        }
    }

    /// Shows the entry `id` as `update` makes it before the worker has answered, in every list that has it and in the
    /// order the worker sends: what is done to it next builds on that. The worker's next lists replace these optimistic
    /// ones (the old values, after a failure).
    pub(super) fn show_update(&mut self, id: EntryId, update: &NewEntry) {
        self.show_entry(&CalendarEntry {
            id,
            studio: update.studio,
            kind: update.kind,
            time: update.time,
            link: update.link,
            details: update.details.clone(),
        });
    }

    /// Puts `entry` in the place of the one with its id in each list that has one; a list without it stays as it is.
    pub(super) fn show_entry(&mut self, entry: &CalendarEntry) {
        for entries in [&mut self.entries, &mut self.booking_entries] {
            if let Some(shown) = entries.iter_mut().find(|shown| shown.id == entry.id) {
                shown.clone_from(entry);
                entries.sort_by_key(|entry| (entry.time.start(), entry.id));
            }
        }
    }

    /// The studio a new entry starts with that is asked for on the calendar of `scope`: the column's (`clicked`), else the
    /// page's studio, else the first one; on the Overview the first its filter shows, if any.
    fn sheet_studio(&self, clicked: Option<StudioId>, scope: Scope) -> Option<StudioId> {
        let first = self.studios.first().map(|studio| studio.id);
        clicked.or_else(|| match scope {
            Scope::Studio(id) => Some(id),
            Scope::Booking(_) => first,
            Scope::Combined => {
                let mut studios = self.studios.iter().map(|studio| studio.id);
                studios.find(|id| !self.calendars.overview.hides(*id)).or(first)
            }
        })
    }

    /// The display settings and how the calendars were left: their mode and zoom.
    pub(super) fn settings_to_save(&self) -> Settings {
        Settings {
            overview: self.calendars.overview.settings(),
            studio: self.calendars.studio.settings(),
            ..self.settings
        }
    }
}

/// `range` and a break before and after it: the staffing rule needs the entries that end or start that close to the days
/// shown (ADR 0018). The longest break ([`BreakLength::MAX`]), whatever the setting: a change of the break then needs no
/// new watch. The ends saturate at the first and last instant.
pub(crate) fn with_breaks(range: TimeRange) -> TimeRange {
    let longest = BreakLength::MAX.duration();
    let start = range.start().checked_sub(longest).unwrap_or(Timestamp::MIN);
    let end = range.end().checked_add(longest).unwrap_or(Timestamp::MAX);
    TimeRange::new(start, end).unwrap_or(range)
}

/// The start of a new entry made without a click on the grid: the next full hour after `minutes` since midnight, but
/// at the latest 23:00 so the hour fits in the day.
fn next_full_hour(minutes: u16) -> Quarter {
    full_hour(u8::try_from(minutes / 60 + 1).unwrap_or(23).min(23))
}

/// `hour` o'clock.
fn full_hour(hour: u8) -> Quarter {
    Quarter::from_hm(hour, 0).unwrap_or(Quarter::END_OF_DAY)
}

/// The calendar of the Overview, the one of the studio pages and the one of the bookings' pages. Each keeps its own mode
/// and zoom; the date is copied from the one shown to the other of the first two.
#[derive(Debug)]
pub(crate) struct Calendars {
    pub(crate) overview: State,
    pub(crate) studio: State,
    /// Always the Day, on the day of the booking whose page is open; its zoom is not stored.
    pub(crate) booking: State,
}

impl Calendars {
    /// The first two in their stored mode and zoom, that of the bookings' pages in the default zoom, on today of `clock`.
    pub(super) fn new(settings: Settings, clock: fn() -> Timestamp) -> Self {
        let today = oh3_core::local(clock()).0;
        let make = |set: CalendarSettings| State::new(set.mode, set.span, set.weeks, today);
        Self {
            overview: make(settings.overview),
            studio: make(settings.studio),
            booking: State::new(CalendarMode::Day, HourSpan::default(), MonthWeeks::default(), today),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::mid_hour(11 * 60 + 30, 12)]
    #[case::on_the_hour(11 * 60, 12)]
    #[case::after_midnight(10, 1)]
    #[case::last_hour_that_fits(22 * 60 + 59, 23)]
    #[case::at_23(23 * 60, 23)]
    #[case::half_past_23(23 * 60 + 30, 23)]
    #[case::end_of_the_day(23 * 60 + 59, 23)]
    fn a_new_entry_starts_at_the_next_full_hour_clamped_to_23(#[case] minutes: u16, #[case] hour: u8) {
        assert_eq!(next_full_hour(minutes), Quarter::from_hm(hour, 0).unwrap());
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[rstest::rstest]
    #[case::a_day(
        (at("2026-12-13T23:00:00Z"), at("2026-12-14T23:00:00Z")),
        (at("2026-12-13T22:00:00Z"), at("2026-12-15T00:00:00Z"))
    )]
    #[case::at_the_first_instant(
        (Timestamp::MIN, at("2026-12-14T23:00:00Z")),
        (Timestamp::MIN, at("2026-12-15T00:00:00Z"))
    )]
    #[case::at_the_last_instant(
        (at("2026-12-13T23:00:00Z"), Timestamp::MAX),
        (at("2026-12-13T22:00:00Z"), Timestamp::MAX)
    )]
    fn a_watched_range_reaches_the_longest_break_further_on_each_side_up_to_the_ends_of_time(
        #[case] range: (Timestamp, Timestamp),
        #[case] watched: (Timestamp, Timestamp),
    ) {
        let range = TimeRange::new(range.0, range.1).unwrap();

        let widened = with_breaks(range);

        assert_eq!((widened.start(), widened.end()), watched);
    }
}
