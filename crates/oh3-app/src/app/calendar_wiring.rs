//! The app's side of the calendar: its state from the settings and the clock, the watch of the range it shows, the
//! booking sheet its actions open, the bookings it moves, and the mode and zoom it leaves in the settings.

use jiff::Timestamp;
use oh3_core::{Booking, BookingDraft, BookingId, NewBooking, Page, Quarter, StudioId, TimeRange};

use super::OH3App;
use crate::calendar::{CalendarAction, CalendarOutput, State};
use crate::settings::Settings;
use crate::store::{StoreCommand, Watch};

impl OH3App {
    /// This app on another clock (view tests); the calendar starts again on its today.
    #[cfg(test)]
    pub(crate) fn with_clock(mut self, clock: fn() -> Timestamp) -> Self {
        self.clock = clock;
        self.calendar = state(self.settings, clock);
        self
    }

    /// The calendar's state.
    #[cfg(test)]
    pub(crate) fn calendar(&self) -> &State {
        &self.calendar
    }

    /// The open sheet and dialog (view tests open one).
    #[cfg(test)]
    pub(crate) fn dialogs_mut(&mut self) -> &mut crate::dialogs::Dialogs {
        &mut self.dialogs
    }

    /// Watches the range the calendar showed, if the page showed one, and does what the user asked of it; else tells
    /// the calendar it was hidden.
    pub(super) fn calendar_shown(&mut self, shown: Option<CalendarOutput>) {
        match shown {
            Some(output) => {
                self.watch(Watch {
                    calendar: Some(output.range),
                    ..self.watch
                });
                if let Some(action) = output.action {
                    self.calendar_action(action);
                }
            }
            None => self.calendar.hidden(),
        }
    }

    /// Watches the open booking sheet's day as well (its overlap warning needs the bookings of it), and stops
    /// when the sheet is closed.
    pub(super) fn watch_sheet_day(&mut self) {
        self.watch(Watch {
            sheet_day: self.dialogs.sheet_day(),
            ..self.watch
        });
    }

    /// Does what `action` asks for: opens the booking sheet for a new booking (the next full hour today, at the slot
    /// clicked or over the range dragged) or for the edit of a booking of the current watch; a booking dropped at
    /// another time is stored without a sheet.
    fn calendar_action(&mut self, action: CalendarAction) {
        match action {
            CalendarAction::NewBooking => {
                let (today, minutes) = oh3_core::local((self.clock)());
                let draft = BookingDraft::new_at(self.sheet_studio(None), today, next_full_hour(minutes));
                self.dialogs.open_new_booking(draft);
            }
            CalendarAction::NewAt { studio, date, start } => {
                let draft = BookingDraft::new_at(self.sheet_studio(studio), date, start);
                self.dialogs.open_new_booking(draft);
            }
            CalendarAction::NewRange {
                studio,
                date,
                start,
                end,
            } => {
                let draft = BookingDraft {
                    end,
                    ..BookingDraft::new_at(self.sheet_studio(studio), date, start)
                };
                self.dialogs.open_new_booking(draft);
            }
            CalendarAction::Reschedule { id, time } => self.reschedule(id, time),
            CalendarAction::OpenBooking(id) => {
                if let Some(booking) = self.bookings.iter().find(|booking| booking.id == id) {
                    self.dialogs.open_edit_booking(booking);
                }
            }
        }
    }

    /// Stores the booking `id` at `time` with nothing else changed, and shows it there at once.
    fn reschedule(&mut self, id: BookingId, time: TimeRange) {
        let Some(booking) = self.bookings.iter().find(|booking| booking.id == id) else {
            return;
        };
        let update = NewBooking {
            studio: booking.studio,
            kind: booking.kind,
            time,
            details: booking.details.clone(),
        };
        self.show_update(id, &update);
        self.send(StoreCommand::UpdateBooking(id, Box::new(update)));
    }

    /// Shows the booking `id` as `update` makes it before the worker has answered, in the order the worker sends: what
    /// is done to it next builds on that. The worker's next list replaces this optimistic one (the old values, after a
    /// failure).
    pub(super) fn show_update(&mut self, id: BookingId, update: &NewBooking) {
        for booking in self.bookings.iter_mut().filter(|booking| booking.id == id) {
            *booking = Booking {
                id,
                studio: update.studio,
                kind: update.kind,
                time: update.time,
                details: update.details.clone(),
            };
        }
        self.bookings.sort_by_key(|booking| (booking.time.start(), booking.id));
    }

    /// The studio a new booking starts with: the column's (`clicked`), else the page's studio, else the first studio
    /// the Overview's filter shows, else the first.
    fn sheet_studio(&self, clicked: Option<StudioId>) -> Option<StudioId> {
        let page = match self.navigation.page() {
            Page::Studio(id) => Some(id),
            _ => None,
        };
        clicked.or(page).or_else(|| {
            self.studios
                .iter()
                .find(|studio| !self.calendar.hides(studio.id))
                .or(self.studios.first())
                .map(|studio| studio.id)
        })
    }

    /// The display settings and how the calendar was left: its mode and zoom.
    pub(super) fn settings_to_save(&self) -> Settings {
        Settings {
            calendar_mode: self.calendar.mode(),
            calendar_span: self.calendar.span(),
            calendar_weeks: self.calendar.weeks(),
            ..self.settings
        }
    }
}

/// The start of a new booking made without a click on the grid: the next full hour after `minutes` since midnight, but
/// at the latest 23:00 so the hour fits in the day.
fn next_full_hour(minutes: u16) -> Quarter {
    let hour = (minutes / 60 + 1).min(23);
    Quarter::from_hm(u8::try_from(hour).unwrap_or(23), 0).unwrap_or(Quarter::END_OF_DAY)
}

/// The calendar in the stored mode and zoom, on today of `clock`.
pub(super) fn state(settings: Settings, clock: fn() -> Timestamp) -> State {
    State::new(
        settings.calendar_mode,
        settings.calendar_span,
        settings.calendar_weeks,
        oh3_core::local(clock()).0,
    )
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
    fn a_new_booking_starts_at_the_next_full_hour_clamped_to_23(#[case] minutes: u16, #[case] hour: u8) {
        assert_eq!(next_full_hour(minutes), Quarter::from_hm(hour, 0).unwrap());
    }
}
