//! The calendar: Berlin wall-clock time on the quarter-hour grid (ADR 0013).

mod time;

pub use time::{Quarter, TimeRange, at, berlin, day_range, floor_quarter, local, snap};
