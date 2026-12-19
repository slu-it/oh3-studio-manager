//! Whole-app view tests of the calendar on a fixed clock, Monday 14 December 2026, 11:30 in Berlin: they start the app
//! (`OH3App`) and drive the calendar through its pages, the entry sheet and the fake worker. The tests of the calendar
//! alone are in `oh3-calendar` (ADR 0022); its fixture and helpers come from `oh3_calendar::test_support`.

mod app;
mod booking_page;
mod deleted_customer;
mod drag;
mod drag_booking;
mod drag_cancel;
mod drag_entry;
mod drag_press;
mod entry_booking;
mod entry_save;
mod entry_sheet;
mod pages;

use crate::app::OH3App;
use egui::accesskit::Role;
use egui::{Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_calendar::State;
use oh3_calendar::test_support::*;
use oh3_core::{CalendarEntry, CalendarMode, CalendarView, EntryId, Quarter, StudioColor, TimeRange, at};
use oh3_ui::test_support::{coloured, id, kind};

impl HasCalendar for OH3App {
    fn calendar_state(&self) -> &State {
        self.shown_calendar()
    }
}
