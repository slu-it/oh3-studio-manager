//! What lies on the day and week grid's columns: the booking blocks, and the drag that selects a range or
//! moves or resizes a booking.

use egui::{Color32, CursorIcon, PointerButton, Pos2, Rect, Response, TextStyle, WidgetText, vec2};
use oh3_core::{Booking, BookingId, BookingType, Studio, lanes};

use super::block::{self, Block, TEXT_PADDING};
use super::drag::{self, Drag, End, Part};
use super::grid::{Grid, column_bookings};
use super::{CalendarAction, format};
use crate::studio_colors::{self, contrast_mark};
use crate::style::{BLOCK_CORNER, CALENDAR_HEADER_HEIGHT, TIME_AXIS_WIDTH, selection_fill};

/// Every column's blocks, side by side where they overlap (the content is at `origin`); returns the booking whose
/// block was clicked. A block that a press drags starts the drag `state`, unless there is one.
pub(super) fn blocks(ui: &egui::Ui, grid: &Grid<'_>, origin: Pos2, state: &mut Option<Drag>) -> Option<BookingId> {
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
            let Some((studio, kind)) = studio_and_kind(grid, booking) else {
                continue;
            };
            let rect = grid
                .geometry
                .block_rect(column_rect, start, end, placement.lane, placement.lanes);
            let block = Block {
                rect: rect.translate(origin.to_vec2()),
                fill: studio_colors::fill(studio.color, ui.visuals().dark_mode),
                striped: kind.is_some_and(|kind| kind.striped),
                kind: kind.map(|kind| kind.name.as_str()),
                main: block::main_text(&booking.details),
                time: format::time_span(start, end),
                studio: studio.name.as_str(),
                faded: state.is_some_and(|drag| drag.booking() == Some(booking.id)),
            };
            let id = ui.scope_id().with(("calendar block", booking.id, column.date));
            let response = block::show(ui, id, &block);
            keep_block_in_view(ui, &response);
            if response.clicked() {
                clicked = Some(booking.id);
            }
            let over_edge = ui
                .input(|input| input.pointer.hover_pos())
                .is_some_and(|pos| drag::part_at(block.rect.y_range(), pos.y) != Part::Middle);
            if response.hovered() && over_edge && drag::is_draggable(booking) {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            }
            if state.is_none() && is_dragged(ui, &response) {
                let pressed = ui.input(|input| input.pointer.press_origin());
                *state = pressed.and_then(|pressed| {
                    let part = drag::part_at(block.rect.y_range(), pressed.y);
                    Drag::of_booking(booking, *column, part, grid.geometry.minutes_at(pressed.y - origin.y))
                });
            }
        }
    }
    clicked
}

/// The studio and the known type of `booking`; `None` when its studio is unknown.
fn studio_and_kind<'a>(grid: &Grid<'a>, booking: &Booking) -> Option<(&'a Studio, Option<&'a BookingType>)> {
    let studio = grid.data.studios.iter().find(|studio| studio.id == booking.studio)?;
    let kind = booking
        .kind
        .and_then(|kind| grid.data.booking_types.iter().find(|known| known.id == kind));
    Some((studio, kind))
}

/// Scrolls a block that has just gained keyboard focus into view below the header row and right of the time axis,
/// which cover the viewport's top and left edges (`style::keep_focus_in_view` would scroll it under them).
fn keep_block_in_view(ui: &egui::Ui, response: &egui::Response) {
    if response.gained_focus() {
        let margin = vec2(TIME_AXIS_WIDTH, CALENDAR_HEADER_HEIGHT);
        ui.scroll_to_rect(Rect::from_min_max(response.rect.min - margin, response.rect.max), None);
    }
}

/// Whether the press on `response` has just become, or still is, a drag: it can no longer end in a click. egui starts
/// the drag of a thin widget as soon as the pointer leaves it, which a release may still turn into a click.
pub(super) fn is_dragged(ui: &egui::Ui, response: &Response) -> bool {
    response.dragged_by(PointerButton::Primary) && ui.input(|input| input.pointer.is_decidedly_dragging())
}

/// The drag a press on the empty space of the grid (its content at `origin`) starts: a range from the quarter pressed.
pub(super) fn select(ui: &egui::Ui, grid: &Grid<'_>, origin: Pos2) -> Option<Drag> {
    let pressed = ui.input(|input| input.pointer.press_origin())?;
    let (index, pressed) = grid.geometry.slot_at(pressed - origin.to_vec2())?;
    let column = *grid.columns.get(index)?;
    Some(Drag::Select { column, pressed })
}

/// Moves the drag in progress with the pointer, if there is one: paints what it stands for over the blocks of the grid
/// (its content at `origin`), and on the release ends it and returns what it asks for.
pub(super) fn follow(ui: &egui::Ui, grid: &Grid<'_>, origin: Pos2, state: &mut Option<Drag>) -> Option<CalendarAction> {
    let drag = (*state)?;
    let (end, pos) = ui.input(|input| (drag::end(&input.events), input.pointer.interact_pos()));
    let pos = match end {
        Some(End::Drop(pos)) => Some(pos),
        None => pos,
    };
    let target = pos.and_then(|pos| {
        let pos = pos - origin.to_vec2();
        let under = grid.geometry.nearest_column(pos.x)?;
        drag.target(grid.columns, under, grid.geometry.minutes_at(pos.y))
    });
    let Some(target) = target else {
        *state = None;
        return None;
    };
    if let Some(cursor) = drag.cursor() {
        ui.ctx().set_cursor_icon(cursor);
    }
    let rect = grid
        .geometry
        .block_rect(
            grid.geometry.column_rect(target.column),
            target.start.minutes(),
            target.end.minutes(),
            0,
            1,
        )
        .translate(origin.to_vec2());
    let booking = drag
        .booking()
        .and_then(|id| grid.data.bookings.iter().find(|booking| booking.id == id));
    let tag = if let Some((studio, kind)) = booking.and_then(|booking| studio_and_kind(grid, booking)) {
        let fill = studio_colors::fill(studio.color, ui.visuals().dark_mode);
        block::paint_fill(ui.painter(), rect, fill, kind.is_some_and(|kind| kind.striped));
        fill
    } else {
        ui.painter()
            .rect_filled(rect, BLOCK_CORNER, selection_fill(ui.visuals()));
        ui.visuals().hyperlink_color
    };
    time_tag(
        ui,
        rect,
        tag,
        &format::time_span(target.start.minutes(), target.end.minutes()),
    );
    end?;
    *state = None;
    let column = grid.columns.get(target.column)?;
    match booking {
        Some(booking) => drag::new_time(booking, column.date, target.start, target.end)
            .map(|time| CalendarAction::Reschedule { id: booking.id, time }),
        None => Some(CalendarAction::NewRange {
            studio: column.studio,
            date: column.date,
            start: target.start,
            end: target.end,
        }),
    }
}

/// The time of a dragged range or booking at the top left of its `rect`, on a tag filled `fill`: readable where the
/// rect is shorter than a line of text. It stays inside the visible part of the grid when the rect reaches out of it.
fn time_tag(ui: &egui::Ui, rect: Rect, fill: Color32, text: &str) {
    let galley = WidgetText::from(text).into_galley(ui, None, f32::INFINITY, TextStyle::Small);
    let size = galley.size() + 2.0 * TEXT_PADDING;
    let visible = ui.clip_rect().y_range();
    let top = rect.top().min(visible.max - size.y).max(visible.min);
    let tag = Rect::from_min_size(egui::pos2(rect.left(), top), size);
    ui.painter().rect_filled(tag, BLOCK_CORNER, fill);
    ui.painter().galley(tag.min + TEXT_PADDING, galley, contrast_mark(fill));
}
