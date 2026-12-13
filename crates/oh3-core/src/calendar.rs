//! The calendar: Berlin wall-clock time on the quarter-hour grid, and overlap lanes for drawing (ADR 0013).

mod lanes;
mod time;

pub use lanes::{Placement, clip_to_day, lanes};
pub use time::{Quarter, TimeRange, at, berlin, day_range, floor_quarter, local, snap};
