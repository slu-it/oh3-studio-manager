//! The calendar's sizes and opacities (ADR 0009): what only the day, week and month views and their blocks use. The
//! sizes the calendar shares with other views are in `oh3_ui::style`.

use oh3_ui::style::MIN_TOUCH;

/// Width of the calendar's time axis, left of the columns.
pub(crate) const TIME_AXIS_WIDTH: f32 = 56.0;
/// Height of the calendar's header row above the columns: a touch target.
pub(crate) const CALENDAR_HEADER_HEIGHT: f32 = MIN_TOUCH;
/// Lowest an hour gets in the day and week grid, however low the window: room for its axis label (a Small text row of
/// 15 to 16 pt). What no longer fits scrolls.
pub(crate) const MIN_HOUR_HEIGHT: f32 = 18.0;
/// Narrowest a studio's column gets in the combined Day view; more studios than fit scroll sideways.
pub(crate) const MIN_STUDIO_COLUMN: f32 = 120.0;
/// Gap between an entry block and its lane's edges, on every side.
pub(crate) const BLOCK_INSET: f32 = 1.0;
/// Width of the line marking the current time.
pub(crate) const NOW_LINE_WIDTH: f32 = 2.0;
/// Diameter of the dot at the now line's left end.
pub(crate) const NOW_DOT: f32 = 8.0;
/// Height of the month view's weekday header row.
pub(crate) const MONTH_HEADER_HEIGHT: f32 = 32.0;
/// Height of the row at the top of a month cell that holds the day number.
pub(crate) const MONTH_NUMBER_ROW: f32 = 28.0;
/// Diameter of the circle behind today's day number.
pub(crate) const MONTH_NUMBER_CIRCLE: f32 = 24.0;
/// Space between a month cell's edges and its day number and chips.
pub(crate) const MONTH_CELL_PADDING: f32 = 4.0;
/// Height of an entry chip in a month cell, and the gap between two chips.
pub(crate) const MONTH_CHIP_HEIGHT: f32 = 20.0;
pub(crate) const MONTH_CHIP_GAP: f32 = 2.0;
/// Height of a studio filter chip on the Overview: a touch target.
pub(crate) const FILTER_CHIP_HEIGHT: f32 = MIN_TOUCH;
/// Widest a filter chip's name gets before it is truncated.
pub(crate) const FILTER_CHIP_MAX_TEXT: f32 = 240.0;
/// Height of the zones at the top and the bottom of an entry block that a drag changes its start or end by; at most a
/// quarter of the block, so every block keeps a middle to move it by.
pub(crate) const RESIZE_HANDLE: f32 = 8.0;
/// How opaque an entry's block at its old place is while it is dragged.
pub(crate) const FADED_OPACITY: f32 = 0.4;
/// How far an entry that is none of the booking whose page it is on moves from the panel toward its own colours: far
/// enough to see its studio, faint enough that the booking's own entries stand out.
pub(crate) const BEHIND_OPACITY: f32 = 0.25;
