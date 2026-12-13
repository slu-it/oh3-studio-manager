//! The app's side of the calendar: its state from the settings and the clock, the watch of the range it shows, and
//! the mode and zoom it leaves in the settings.

use jiff::Timestamp;

use super::OH3App;
use crate::calendar::{CalendarOutput, State};
use crate::settings::Settings;
use crate::store::Watch;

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

    /// Watches the range the calendar showed, if the page showed one; else tells the calendar it was hidden. Its
    /// actions (New booking, a block's click) are for the booking sheet of a later package.
    pub(super) fn calendar_shown(&mut self, shown: Option<CalendarOutput>) {
        match shown {
            Some(output) => self.watch(Watch {
                calendar: Some(output.range),
                ..self.watch
            }),
            None => self.calendar.hidden(),
        }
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

/// The calendar in the stored mode and zoom, on today of `clock`.
pub(super) fn state(settings: Settings, clock: fn() -> Timestamp) -> State {
    State::new(
        settings.calendar_mode,
        settings.calendar_span,
        settings.calendar_weeks,
        oh3_core::local(clock()).0,
    )
}
