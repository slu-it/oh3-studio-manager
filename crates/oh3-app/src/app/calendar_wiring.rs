//! The app's side of the calendar: its state from the settings and the clock, the watch of the range it shows, the
//! entry sheet its actions open, the entries it moves, and the mode and zoom it leaves in the settings.

use jiff::Timestamp;
use oh3_core::{CalendarEntry, EntryDraft, EntryId, NewEntry, Page, Quarter, StudioId, TimeRange};

use super::OH3App;
use crate::calendar::{CalendarAction, CalendarOutput, State};
use crate::settings::{CalendarSettings, Settings};
use crate::store::{StoreCommand, Watch};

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
            _ => &self.calendars.overview,
        }
    }

    /// The studio pages' calendar.
    #[cfg(test)]
    pub(crate) fn studio_calendar(&self) -> &State {
        &self.calendars.studio
    }

    /// Opens `page` as a click in the sidebar would, without a pointer (view tests).
    #[cfg(test)]
    pub(crate) fn go(&mut self, page: Page) {
        self.navigation.go(page);
    }

    /// The open sheet and dialog (view tests open one).
    #[cfg(test)]
    pub(crate) fn dialogs_mut(&mut self) -> &mut crate::dialogs::Dialogs {
        &mut self.dialogs
    }

    /// Watches the range the calendar showed, if the page showed one, and does what the user asked of it. The date
    /// goes on to the other calendar, and every calendar this frame did not draw is told it was hidden: coming back
    /// to its page scrolls to the top hour again and ends a press.
    pub(super) fn calendar_shown(&mut self, shown: Option<CalendarOutput>) {
        // The page that was drawn: the pages that show a calendar never navigate, so it is still the open one.
        let on_studio = matches!(self.navigation.page(), Page::Studio(_));
        if let Some(output) = shown {
            let (this, other) = self.calendars.pair(on_studio);
            other.set_date(this.date());
            other.hidden();
            self.watch(Watch {
                calendar: Some(output.range),
                ..self.watch
            });
            if let Some(action) = output.action {
                self.calendar_action(action);
            }
        } else {
            self.calendars.overview.hidden();
            self.calendars.studio.hidden();
        }
    }

    /// Watches the open entry sheet's day as well (its overlap warning needs the entries of it), and stops
    /// when the sheet is closed.
    pub(super) fn watch_sheet_day(&mut self) {
        self.watch(Watch {
            sheet_day: self.dialogs.sheet_day(),
            ..self.watch
        });
    }

    /// Opens the booking the user asked for in an entry's sheet, which has closed: its sheet, on the Bookings page. The
    /// next frame draws both; the event that asked for it makes egui request one.
    pub(super) fn open_booking(&mut self, now: Timestamp) {
        let asked = self.dialogs.take_booking_to_open();
        if let Some(summary) = asked.and_then(|id| self.directory.booking(id)) {
            self.navigation.go(Page::Bookings);
            let today = oh3_core::local(now).0;
            self.dialogs.open_edit_booking(summary, today, &self.directory);
        }
    }

    /// Does what `action` asks for: opens the entry sheet for a new entry (the next full hour today, at the slot
    /// clicked or over the range dragged) or for the edit of an entry of the current watch; an entry dropped at
    /// another time is stored without a sheet.
    fn calendar_action(&mut self, action: CalendarAction) {
        match action {
            CalendarAction::NewEntry => {
                let (today, minutes) = oh3_core::local((self.clock)());
                let draft = EntryDraft::new_at(self.sheet_studio(None), today, next_full_hour(minutes));
                self.dialogs.open_new_entry(draft);
            }
            CalendarAction::NewAt { studio, date, start } => {
                let draft = EntryDraft::new_at(self.sheet_studio(studio), date, start);
                self.dialogs.open_new_entry(draft);
            }
            CalendarAction::NewRange {
                studio,
                date,
                start,
                end,
            } => {
                let draft = EntryDraft {
                    end,
                    ..EntryDraft::new_at(self.sheet_studio(studio), date, start)
                };
                self.dialogs.open_new_entry(draft);
            }
            CalendarAction::Reschedule { id, time } => self.reschedule(id, time),
            CalendarAction::OpenEntry(id) => {
                if let Some(entry) = self.entries.iter().find(|entry| entry.id == id) {
                    self.dialogs.open_edit_entry(entry);
                }
            }
        }
    }

    /// Stores the entry `id` at `time` with nothing else changed, and shows it there at once.
    fn reschedule(&mut self, id: EntryId, time: TimeRange) {
        let Some(entry) = self.entries.iter().find(|entry| entry.id == id) else {
            return;
        };
        let update = NewEntry {
            studio: entry.studio,
            kind: entry.kind,
            time,
            link: entry.link,
            details: entry.details.clone(),
        };
        self.show_update(id, &update);
        self.send(StoreCommand::UpdateEntry(id, Box::new(update)));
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

    /// The studio a new entry starts with: the column's (`clicked`), else the page's studio, else the first studio
    /// the Overview's filter shows, else the first.
    fn sheet_studio(&self, clicked: Option<StudioId>) -> Option<StudioId> {
        let page = match self.navigation.page() {
            Page::Studio(id) => Some(id),
            _ => None,
        };
        clicked.or(page).or_else(|| {
            self.studios
                .iter()
                .find(|studio| !self.calendars.overview.hides(studio.id))
                .or(self.studios.first())
                .map(|studio| studio.id)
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

/// The start of a new entry made without a click on the grid: the next full hour after `minutes` since midnight, but
/// at the latest 23:00 so the hour fits in the day.
fn next_full_hour(minutes: u16) -> Quarter {
    let hour = (minutes / 60 + 1).min(23);
    Quarter::from_hm(u8::try_from(hour).unwrap_or(23), 0).unwrap_or(Quarter::END_OF_DAY)
}

/// The calendar of the Overview and the one of the studio pages. Each keeps its own mode and zoom; the date is
/// copied from the one shown to the other.
#[derive(Debug)]
pub(crate) struct Calendars {
    pub(crate) overview: State,
    pub(crate) studio: State,
}

impl Calendars {
    /// Both in their stored mode and zoom, on today of `clock`.
    pub(super) fn new(settings: Settings, clock: fn() -> Timestamp) -> Self {
        let today = oh3_core::local(clock()).0;
        let make = |set: CalendarSettings| State::new(set.mode, set.span, set.weeks, today);
        Self {
            overview: make(settings.overview),
            studio: make(settings.studio),
        }
    }

    /// The calendar drawn (the studio pages' if `studio`) and the other one.
    fn pair(&mut self, studio: bool) -> (&State, &mut State) {
        if studio {
            (&self.studio, &mut self.overview)
        } else {
            (&self.overview, &mut self.studio)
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
}
