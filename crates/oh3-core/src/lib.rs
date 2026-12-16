//! Toolkit-free model and logic of OH3 Studio Manager.
//!
//! No GUI, database or I/O types belong here: commands go in, state comes out, and everything is testable as plain
//! Rust. The only clock and randomness reads are the ids' `new()` (`StudioId`, `BookingId`, `BookingTypeId`); "now"
//! and "today" are always parameters.

mod booking;
mod calendar;
mod language;
mod navigation;
mod settings;
mod studio;

pub use booking::{
    Booking, BookingDetails, BookingDraft, BookingId, BookingType, BookingTypeId, DetailErrors, DraftErrors,
    FieldError, MAX_TYPE_NAME_CHARS, NewBooking, RawDetails, SEED_BOOKING_TYPES, StudioError, TimeError, TypeName,
    overlapping,
};
pub use calendar::{
    CORE_HOURS, CalendarMode, CalendarView, DEFAULT_TOP_HOUR, HourSpan, MonthWeeks, Placement, Quarter, TimeRange, at,
    berlin, clip_to_day, clip_to_range, day_range, floor_quarter, iso_week, lanes, local, snap,
};
pub use language::Language;
pub use navigation::{ConfigTab, Navigation, Page, Section};
pub use settings::{LanguageChoice, ThemeChoice};
pub use studio::{MAX_NAME_CHARS, NameError, Studio, StudioColor, StudioId, StudioName, moved};
