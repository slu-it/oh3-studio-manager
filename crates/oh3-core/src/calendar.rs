//! The calendar: Berlin wall-clock time on the quarter-hour grid, the days on screen, and overlap lanes for drawing
//! (ADR 0013).

mod lanes;
mod time;
mod view;

pub use lanes::{Placement, clip_to_day, lanes};
pub use time::{Quarter, TimeRange, at, berlin, day_range, floor_quarter, local, snap};
pub use view::{CORE_HOURS, CalendarMode, CalendarView, DEFAULT_TOP_HOUR, iso_week};
