//! The day and week grid: where columns, hours and blocks go (pure geometry, in points from the content's top left
//! corner), and painting the grid with its sticky header row and time axis.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use oh3_core::{CORE_HOURS, HourSpan};

use crate::style::{BLOCK_INSET, CALENDAR_HEADER_HEIGHT, TIME_AXIS_WIDTH};

/// Minutes in an hour, as a coordinate factor.
const MINUTES_PER_HOUR: f32 = 60.0;
/// Hours from midnight to midnight on the wall clock (the grid's height in hours).
const DAY_HOURS: f32 = 24.0;

/// Where the grid's parts are, in points from the top left corner of the scrolling content: the header row on top
/// (`CALENDAR_HEADER_HEIGHT`), the time axis on the left (`TIME_AXIS_WIDTH`), then the columns side by side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Geometry {
    /// Height of one hour.
    pub(crate) hour_height: f32,
    /// Width of each column.
    pub(crate) column_width: f32,
    /// Number of columns.
    pub(crate) columns: usize,
    /// Width of the content: the viewport's, or more when the columns need it.
    pub(crate) width: f32,
}

impl Geometry {
    /// The grid in a viewport of `viewport` size with `columns` columns sharing its width equally, each at least
    /// `min_column` wide (wider content scrolls sideways), and `span` hours in the body's height.
    pub(crate) fn new(viewport: Vec2, columns: usize, min_column: f32, span: HourSpan) -> Geometry {
        let column_width = if columns == 0 {
            0.0
        } else {
            ((viewport.x - TIME_AXIS_WIDTH) / as_f32(columns)).max(min_column)
        };
        Geometry {
            hour_height: span.hour_height(body_height(viewport.y)),
            column_width,
            columns,
            width: viewport.x.max(TIME_AXIS_WIDTH + column_width * as_f32(columns)),
        }
    }

    /// The content's size: as wide as [`Geometry::width`], the header row and 24 hours tall.
    pub(crate) fn content_size(&self) -> Vec2 {
        vec2(self.width, self.y_at(DAY_HOURS * MINUTES_PER_HOUR))
    }

    /// Column `index` from 00:00 to 24:00, below the header row.
    pub(crate) fn column_rect(&self, index: usize) -> Rect {
        let left = TIME_AXIS_WIDTH + self.column_width * as_f32(index);
        Rect::from_min_max(
            pos2(left, CALENDAR_HEADER_HEIGHT),
            pos2(left + self.column_width, self.content_size().y),
        )
    }

    /// The column at `x`, if any.
    pub(crate) fn column_at(&self, x: f32) -> Option<usize> {
        (0..self.columns).find(|&index| {
            let rect = self.column_rect(index);
            rect.left() <= x && x < rect.right()
        })
    }

    /// The y of `minutes` since midnight.
    pub(crate) fn y_at(&self, minutes: f32) -> f32 {
        CALENDAR_HEADER_HEIGHT + minutes / MINUTES_PER_HOUR * self.hour_height
    }

    /// The minutes since midnight at `y`; the inverse of [`Geometry::y_at`].
    pub(crate) fn minutes_at(&self, y: f32) -> f32 {
        (y - CALENDAR_HEADER_HEIGHT) / self.hour_height * MINUTES_PER_HOUR
    }

    /// A block from `start` to `end` minutes in lane `lane` of `lanes` of `column`: the lane's share of the column's
    /// width, inset by `BLOCK_INSET` on every side.
    pub(crate) fn block_rect(&self, column: Rect, start: u16, end: u16, lane: usize, lanes: usize) -> Rect {
        let lane_width = column.width() / as_f32(lanes.max(1));
        let left = column.left() + lane_width * as_f32(lane);
        Rect::from_min_max(
            pos2(left, self.y_at(f32::from(start))),
            pos2(left + lane_width, self.y_at(f32::from(end))),
        )
        .shrink(BLOCK_INSET)
    }

    /// The y ranges outside the core hours: midnight to their start, their end to midnight.
    pub(crate) fn shade_bands(&self) -> [(f32, f32); 2] {
        let (first, end) = CORE_HOURS;
        let hour_y = |hour: u8| self.y_at(f32::from(hour) * MINUTES_PER_HOUR);
        [(hour_y(0), hour_y(first)), (hour_y(end), hour_y(24))]
    }
}

/// The body's height (the viewport less the header row) in a viewport `viewport_height` tall.
pub(crate) fn body_height(viewport_height: f32) -> f32 {
    (viewport_height - CALENDAR_HEADER_HEIGHT).max(0.0)
}

/// The vertical scroll offset that puts `hour` at the top of the body, within the scroll range.
pub(crate) fn offset_for_top(hour: f32, hour_height: f32, body_height: f32) -> f32 {
    clamp_offset(hour * hour_height, hour_height, body_height)
}

/// The hour at the middle of the body when it is scrolled to `offset`.
pub(crate) fn centre_hour(offset: f32, hour_height: f32, body_height: f32) -> f32 {
    (offset + body_height / 2.0) / hour_height
}

/// The vertical scroll offset that puts `hour` at the middle of the body, within the scroll range.
pub(crate) fn offset_for_centre(hour: f32, hour_height: f32, body_height: f32) -> f32 {
    clamp_offset(hour * hour_height - body_height / 2.0, hour_height, body_height)
}

/// `offset` within the scroll range of a day of `hour_height` hours in a body `body_height` tall.
fn clamp_offset(offset: f32, hour_height: f32, body_height: f32) -> f32 {
    offset.clamp(0.0, (DAY_HOURS * hour_height - body_height).max(0.0))
}

/// A column count or index as a coordinate factor; a calendar never has anywhere near 65 535 columns.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests;
