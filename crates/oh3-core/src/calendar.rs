//! The calendar: Berlin wall-clock time on the quarter-hour grid, the days on screen, zoom, and overlap lanes
//! for drawing (ADR 0013).

mod lanes;
mod time;
mod view;
mod zoom;

pub use lanes::{Placement, clip_to_day, clip_to_range, lanes};
pub(crate) use time::berlin;
pub use time::{Quarter, TimeRange, at, day_range, floor_quarter, local, snap};
pub use view::{CORE_HOURS, CalendarMode, CalendarView, DEFAULT_TOP_HOUR, iso_week};
pub use zoom::{HourSpan, MonthWeeks};
