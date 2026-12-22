//! Toolkit-free model and logic of OH3 Studio Manager.
//!
//! No GUI, database or I/O types belong here: commands go in, state comes out, and everything is testable as plain
//! Rust. The only clock and randomness reads are the ids' `new()` (`StudioId`, `EntryId`, `EntryTypeId`, `CustomerId`,
//! `BookingId`); "now" and "today" are always parameters.

mod availability;
mod booking;
mod calendar;
mod customer;
mod entry;
mod language;
mod navigation;
mod rest_days;
mod settings;
mod staffing;
mod studio;
mod text;
mod unpaid;
mod upcoming;

pub use availability::{
    DayBusy, StudioEntry, availability, availability_read_range, close_rest_days, item_days, public_days,
    studio_entries,
};
pub use booking::{
    BookedEntry, Booking, BookingDraft, BookingErrors, BookingId, BookingInfo, BookingStatus, BookingSummary,
    NewBooking, RawBooking, moved_to_day,
};
pub use calendar::{
    CORE_HOURS, CalendarMode, CalendarView, DEFAULT_TOP_HOUR, HourSpan, MonthWeeks, Placement, Quarter, TimeRange, at,
    berlin, clip_to_day, clip_to_range, day_range, floor_quarter, iso_week, lanes, local, snap,
};
pub use customer::{Customer, CustomerDetails, CustomerErrors, CustomerId, RawCustomer, email_owner, similar};
pub use entry::{
    CalendarEntry, DetailErrors, DraftErrors, EntryDetails, EntryDraft, EntryId, EntryLink, EntryType, EntryTypeId,
    MAX_TYPE_NAME_CHARS, NewEntry, RawDetails, SEED_ENTRY_TYPES, StaffingRole, StudioError, TimeError, TypeFields,
    TypeName, TypePattern, overlapping,
};
pub use language::Language;
pub use navigation::{ConfigTab, Navigation, Page, Section};
pub use rest_days::RestDays;
pub use settings::{BackupInterval, LanguageChoice, ThemeChoice};
pub use staffing::{
    BreakLength, Busy, Conflicts, Counted, EntryConflicts, PeopleWorking, Planning, Staffed, conflicts,
    draft_conflicts, staffed_entries,
};
pub use studio::{MAX_NAME_CHARS, NameError, Studio, StudioColor, StudioId, StudioName, moved};
pub use text::{FieldError, matches, sort_key};
pub use unpaid::{editing, unpaid};
pub use upcoming::{booking_upcoming_for, entry_upcoming_for, is_overdue, is_upcoming, refused_for_deleted};
