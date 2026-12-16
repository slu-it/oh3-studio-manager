//! The booking blocks of the day and week grid.

use egui::{Rect, vec2};
use oh3_core::{BookingId, lanes};

use super::block::{self, Block};
use super::format;
use super::grid::{Grid, column_bookings};
use crate::studio_colors;
use crate::style::{CALENDAR_HEADER_HEIGHT, TIME_AXIS_WIDTH};

/// Every column's blocks, side by side where they overlap; returns the booking whose block was clicked.
pub(super) fn blocks(ui: &egui::Ui, grid: &Grid<'_>, to_screen: &impl Fn(Rect) -> Rect) -> Option<BookingId> {
    let dark = ui.visuals().dark_mode;
    let mut clicked = None;
    for (index, column) in grid.columns.iter().enumerate() {
        let column_rect = grid.geometry.column_rect(index);
        let items = column_bookings(*column, grid.data);
        let keyed: Vec<(usize, u16, u16)> = items
            .iter()
            .enumerate()
            .map(|(key, &(_, start, end))| (key, start, end))
            .collect();
        for placement in lanes(&keyed) {
            let (booking, start, end) = items[placement.key];
            let Some(studio) = grid.data.studios.iter().find(|studio| studio.id == booking.studio) else {
                continue;
            };
            let kind = booking
                .kind
                .and_then(|kind| grid.data.booking_types.iter().find(|known| known.id == kind));
            let rect = grid
                .geometry
                .block_rect(column_rect, start, end, placement.lane, placement.lanes);
            let block = Block {
                rect: to_screen(rect),
                fill: studio_colors::fill(studio.color, dark),
                striped: kind.is_some_and(|kind| kind.striped),
                kind: kind.map(|kind| kind.name.as_str()),
                main: block::main_text(&booking.details),
                time: format::time_span(start, end),
                studio: studio.name.as_str(),
            };
            let id = ui.scope_id().with(("calendar block", booking.id, column.date));
            let response = block::show(ui, id, &block);
            keep_block_in_view(ui, &response);
            if response.clicked() {
                clicked = Some(booking.id);
            }
        }
    }
    clicked
}

/// Scrolls a block that has just gained keyboard focus into view below the header row and right of the time axis,
/// which cover the viewport's top and left edges (`style::keep_focus_in_view` would scroll it under them).
fn keep_block_in_view(ui: &egui::Ui, response: &egui::Response) {
    if response.gained_focus() {
        let margin = vec2(TIME_AXIS_WIDTH, CALENDAR_HEADER_HEIGHT);
        ui.scroll_to_rect(Rect::from_min_max(response.rect.min - margin, response.rect.max), None);
    }
}
