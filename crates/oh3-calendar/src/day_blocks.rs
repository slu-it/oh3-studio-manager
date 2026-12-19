//! What lies on the day and week grid's columns: the entry blocks, and the drag that selects a range or
//! moves or resizes an entry.

use egui::{Color32, CursorIcon, Pos2, Rect, Response, TextStyle, WidgetText, style::ScrollAnimation, vec2};
use oh3_core::{
    BookingStatus, CalendarEntry, Conflicts, EntryId, EntryType, Studio, TimeRange, TypePattern, day_range, lanes,
};
use std::sync::Arc;

use super::block::{self, Block, Look, TEXT_PADDING};
use super::drag::{self, Drag, End, Gesture, Part, Press, Pressed, Target};
use super::grid::{Column, Grid, column_entries};
use super::staffing_marks::{self, Staffing};
use super::{CalendarAction, CalendarData};
use crate::style::{CALENDAR_HEADER_HEIGHT, TIME_AXIS_WIDTH, selection_fill};
use oh3_ui::format;
use oh3_ui::studio_colors::{self, contrast_mark};
use oh3_ui::style::BLOCK_CORNER;

/// What the pointer or the keyboard did to the blocks in a frame.
#[derive(Debug, Default)]
pub(super) struct Blocks {
    /// The entry whose block was clicked, as egui sees it.
    pub(super) clicked: Option<EntryId>,
    /// The entry whose block is the topmost at the point pressed.
    pub(super) pressed: Option<Pressed>,
    /// Whether a block has just gained the keyboard focus.
    pub(super) focused: bool,
}

/// Every column's blocks, side by side where they overlap (the content is at `origin`) with the marks of `staffing`;
/// `pressed` is where the pointer was pressed in this frame and `drag` the drag in progress.
pub(super) fn blocks(
    ui: &egui::Ui,
    grid: &Grid<'_>,
    staffing: Option<Staffing<'_>>,
    origin: Pos2,
    pressed: Option<Pos2>,
    drag: Option<Drag>,
) -> Blocks {
    let mut out = Blocks::default();
    for (index, column) in grid.columns.iter().enumerate() {
        let column_rect = grid.geometry.column_rect(index);
        let day = day_range(column.date);
        let items = column_entries(*column, grid.data);
        let keyed: Vec<(usize, u16, u16)> = items
            .iter()
            .enumerate()
            .map(|(key, &(_, start, end))| (key, start, end))
            .collect();
        for placement in lanes(&keyed) {
            let (entry, start, end) = items[placement.key];
            let Some((studio, kind)) = studio_and_kind(grid.data, entry) else {
                continue;
            };
            let rect = grid
                .geometry
                .block_rect(column_rect, start, end, placement.lane, placement.lanes)
                .translate(origin.to_vec2());
            // The old place of a dragged entry shows no marks: they are on the preview.
            let faded = drag.is_some_and(|drag| drag.entry() == Some(entry.id));
            let conflicts = staffing_marks::of_part(staffing, entry.id, column.date).filter(|_| !faded);
            let y_at = |minutes: u16| origin.y + grid.geometry.y_at(f32::from(minutes));
            let block = Block {
                rect,
                look: look(ui, grid.data, entry, studio, kind),
                status: status(grid.data, entry),
                kind: kind.map(|kind| kind.name.as_str()),
                main: block::main_text(entry.details.title(), entry.link, grid.data.directory),
                time: format::time_span(start, end),
                studio: studio.name.as_str(),
                faded,
                notes: block::notes(entry.details.note(), entry.link, grid.data.directory),
                // A part without bars says nothing of the conflict: it lies on another part's day.
                staffing: conflicts.and_then(|conflicts| {
                    staffing_marks::marked(conflicts, (&entry.time, &day), rect, y_at, !grid.data.is_own(entry))
                }),
            };
            let id = ui.scope_id().with(("calendar block", entry.id, column.date));
            let mut response = block::show(ui, id, &block);
            // Conflicts are worked out only from a known planning, which the hover text names the break of.
            if let (Some(conflicts), Some(planning)) = (conflicts.filter(|_| block.staffing.is_some()), grid.planning) {
                response = response.on_hover_ui(|ui| {
                    ui.label(staffing_marks::hover_text(conflicts, column.date, grid.data, planning));
                });
            }
            keep_block_in_view(ui, &response);
            out.focused |= response.gained_focus();
            if response.clicked() {
                out.clicked = Some(entry.id);
            }
            let part_at = |pos: Pos2| drag::part_at(block.rect.y_range(), pos.y);
            let hovered = ui.input(|input| input.pointer.hover_pos()).and_then(part_at);
            if response.hovered()
                && matches!(hovered, Some(Part::Start | Part::End))
                && grid.data.is_own(entry)
                && drag::is_draggable(entry)
            {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            }
            if let Some(pos) = pressed.filter(|pos| block.rect.contains(*pos))
                && let Some(part) = part_at(pos)
            {
                let minutes = grid.geometry.minutes_at(pos.y - origin.y);
                out.pressed = Some(Pressed::Entry {
                    id: entry.id,
                    time: entry.time,
                    drag: Drag::of_entry(entry, *column, part, minutes),
                });
            }
        }
    }
    out
}

/// The studio and the known type of `entry`; `None` when its studio is unknown.
pub(super) fn studio_and_kind<'a>(
    data: &CalendarData<'a>,
    entry: &CalendarEntry,
) -> Option<(&'a Studio, Option<&'a EntryType>)> {
    let studio = data.studios.iter().find(|studio| studio.id == entry.studio)?;
    let kind = entry
        .kind
        .and_then(|kind| data.entry_types.iter().find(|known| known.id == kind));
    Some((studio, kind))
}

/// The status of the booking `entry` is part of; `None` for an entry on its own and while the app does not know the
/// booking.
pub(super) fn status(data: &CalendarData<'_>, entry: &CalendarEntry) -> Option<BookingStatus> {
    data.directory.booking_of(entry.link).map(|booking| booking.status)
}

/// How `entry`, of `studio` and of the type `kind`, looks: on a booking's page, those of others behind its own.
pub(super) fn look(
    ui: &egui::Ui,
    data: &CalendarData<'_>,
    entry: &CalendarEntry,
    studio: &Studio,
    kind: Option<&EntryType>,
) -> Look {
    let pattern = kind.map_or(TypePattern::Plain, |kind| kind.pattern);
    let look = Look::new(studio.color, pattern, status(data, entry), ui.visuals());
    if data.is_own(entry) {
        look
    } else {
        look.behind(ui.visuals())
    }
}

/// Scrolls a block that has just gained keyboard focus into view below the header row and right of the time axis,
/// which cover the viewport's top and left edges (`style::keep_focus_in_view` would scroll it under them).
fn keep_block_in_view(ui: &egui::Ui, response: &egui::Response) {
    if response.gained_focus() {
        let margin = vec2(TIME_AXIS_WIDTH, CALENDAR_HEADER_HEIGHT);
        ui.scroll_to_rect(Rect::from_min_max(response.rect.min - margin, response.rect.max), None);
    }
}

/// Makes the press a gesture once the pointer has moved too far for a click, whichever widget egui gave the press to.
/// From then on it goes by the events alone; to egui it is a drag of `slots`, so nothing else is hovered or dragged.
pub(super) fn begin(ui: &egui::Ui, grid: &Grid<'_>, slots: &Response, press: &mut Press) {
    // A barred press may be one on a dialog or a popup over the grid: that keeps its drag.
    if press.barred || !ui.input(|input| input.pointer.is_decidedly_dragging()) {
        return;
    }
    let Some(on) = press.on.take() else {
        return;
    };
    let touch_held = press.finger.map(|since| ui.input(|input| input.time) - since);
    let entries = grid.data.entries;
    let drag = on.drag(entries).filter(|drag| {
        let held = drag.entry().and_then(|id| entries.iter().find(|entry| entry.id == id));
        held.is_none_or(|entry| grid.data.is_own(entry))
    });
    press.gesture = drag::gesture(touch_held, drag);
    if press.gesture.is_some() {
        ui.ctx().set_dragged_id(slots.id);
    }
}

/// What a click on the grid in this frame asks for: a block opens its entry, the empty space `slots` a new one. The
/// pointer's click counts for what was pressed, the keyboard's and the screen reader's for the block `clicked`.
pub(super) fn click(
    ui: &egui::Ui,
    slots: &Response,
    clicked: Option<EntryId>,
    press: &Press,
) -> Option<CalendarAction> {
    if !ui.input(|input| input.pointer.primary_clicked()) {
        return clicked.map(CalendarAction::OpenEntry);
    }
    if clicked.is_none() && !slots.clicked() {
        return None;
    }
    press.on.map(|on| match on {
        Pressed::Entry { id, .. } => CalendarAction::OpenEntry(id),
        Pressed::Slot(column, start) => CalendarAction::NewAt {
            studio: column.studio,
            date: column.date,
            start,
        },
    })
}

/// Scrolls the grid with a finger that swipes, until it is lifted or the press is barred.
pub(super) fn swipe(ui: &egui::Ui, press: &mut Press) {
    if press.gesture != Some(Gesture::Swipe) {
        return;
    }
    let (end, delta) = ui.input(|input| (drag::end(&input.events), input.pointer.delta()));
    ui.scroll_with_delta_animation(delta, ScrollAnimation::none());
    if end.is_some() || press.barred {
        press.gesture = None;
        // As in `follow`.
        ui.ctx().stop_dragging();
    }
}

/// The slot at `pos` in the grid's content.
pub(super) fn slot(grid: &Grid<'_>, pos: Pos2) -> Option<Pressed> {
    let (index, start) = grid.geometry.slot_at(pos)?;
    Some(Pressed::Slot(*grid.columns.get(index)?, start))
}

/// What the drag in progress points at in a frame.
#[derive(Debug)]
pub(super) struct Aim<'a> {
    drag: Drag,
    end: Option<End>,
    /// `None`: it can go on no longer or was given up.
    shown: Option<Shown<'a>>,
}

/// Where a drag lands in a frame.
#[derive(Debug)]
struct Shown<'a> {
    target: Target,
    column: Column,
    /// The entry dragged, if it is no selection.
    entry: Option<Dragged<'a>>,
    /// The time it would get; `None`: no other than the one it has.
    time: Option<TimeRange>,
}

/// The entry a drag moves or resizes, with what its look needs.
#[derive(Debug, Clone, Copy)]
struct Dragged<'a> {
    entry: &'a CalendarEntry,
    studio: &'a Studio,
    kind: Option<&'a EntryType>,
}

/// What the drag in progress points at, from this frame's pointer (the grid's content at `origin`); `None` without one.
/// A drag that can go on no longer (given up, the press barred, its entry or column gone, the hint instead of the
/// columns, its booking cancelled) points at nothing.
pub(super) fn aim<'a>(ui: &egui::Ui, grid: &Grid<'a>, origin: Pos2, press: &Press) -> Option<Aim<'a>> {
    let drag = press.drag()?;
    let (end, pos) = ui.input(|input| (drag::end(&input.events), input.pointer.interact_pos()));
    let pos = match end {
        Some(End::Drop(pos)) => Some(pos),
        Some(End::Cancel) => None,
        None => pos,
    };
    let shown = pos
        .filter(|_| !press.barred && grid.hint.is_none())
        .and_then(|pos| shown_at(grid, origin, &drag, pos));
    Some(Aim { drag, end, shown })
}

/// What `drag` stands for with the pointer at `pos` (on the screen).
fn shown_at<'a>(grid: &Grid<'a>, origin: Pos2, drag: &Drag, pos: Pos2) -> Option<Shown<'a>> {
    let pos = pos - origin.to_vec2();
    let under = grid.geometry.nearest_column(pos.x)?;
    let target = drag.target(grid.columns, under, grid.geometry.minutes_at(pos.y))?;
    let column = *grid.columns.get(target.column)?;
    let entry = match drag.entry() {
        Some(id) => {
            let entry = grid.data.entries.iter().find(|entry| entry.id == id)?;
            if !grid.data.shows(entry) {
                return None;
            }
            let (studio, kind) = studio_and_kind(grid.data, entry)?;
            Some(Dragged { entry, studio, kind })
        }
        None => None,
    };
    let time = entry.and_then(|held| drag::new_time(held.entry, column.date, target.start, target.end));
    Some(Shown {
        target,
        column,
        entry,
        time,
    })
}

/// The staffing conflicts of the frame: with the entry dragged at its target, if there is one (what the marks would be
/// after the drop), else as stored. `None` while the planning (people working, break) is not known.
pub(super) fn conflicts(ctx: &egui::Context, grid: &Grid<'_>, aim: Option<&Aim<'_>>) -> Option<Arc<Conflicts>> {
    let planning = grid.planning?;
    let moved = aim
        .and_then(|aim| aim.shown.as_ref())
        .and_then(|shown| Some((shown.entry?.entry.id, shown.time?)));
    Some(match moved {
        Some(moved) => staffing_marks::conflicts_moved(ctx, grid.data, planning, moved),
        None => staffing_marks::conflicts(ctx, grid.data, planning),
    })
}

/// Moves the drag in progress with the pointer, if there is one: paints what it stands for over the blocks of the grid
/// (its content at `origin`) with its marks from `staffing`, and on the release ends it and returns what it asks for. A
/// drag that can go on no longer (see [`aim`]) ends without an action.
pub(super) fn follow(
    ui: &egui::Ui,
    grid: &Grid<'_>,
    staffing: Option<Staffing<'_>>,
    origin: Pos2,
    press: &mut Press,
    aim: Option<Aim<'_>>,
) -> Option<CalendarAction> {
    let aim = aim?;
    if let Some(shown) = &aim.shown {
        show_target(ui, grid, staffing, origin, &aim.drag, shown);
    }
    if aim.shown.is_some() && aim.end.is_none() {
        return None;
    }
    press.gesture = None;
    // Without a release egui would keep its drag of the slots, and the next press could drag nothing else. (After a drop
    // it has none.) The rest of this press drags nothing either: egui picks what to drag only on a press.
    ui.ctx().stop_dragging();
    let shown = aim.shown?;
    match shown.entry {
        Some(held) => shown.time.map(|time| CalendarAction::Reschedule {
            id: held.entry.id,
            time,
        }),
        None => Some(CalendarAction::NewRange {
            studio: shown.column.studio,
            date: shown.column.date,
            start: shown.target.start,
            end: shown.target.end,
        }),
    }
}

/// Paints what `drag` stands for at `shown`, with the marks the entry would have there.
fn show_target(
    ui: &egui::Ui,
    grid: &Grid<'_>,
    staffing: Option<Staffing<'_>>,
    origin: Pos2,
    drag: &Drag,
    shown: &Shown<'_>,
) {
    let target = shown.target;
    let column = grid.geometry.column_rect(target.column);
    let (start, end) = (target.start.minutes(), target.end.minutes());
    let rect = grid
        .geometry
        .block_rect(column, start, end, 0, 1)
        .translate(origin.to_vec2());
    let mut below = 0.0;
    let tag = if let Some(Dragged { entry, studio, kind }) = shown.entry {
        look(ui, grid.data, entry, studio, kind).paint(ui.painter(), rect);
        // A part of the entry's day only: dragged onto a day before today the preview has none.
        if let Some(conflicts) = staffing_marks::of_part(staffing, entry.id, shown.column.date) {
            let time = shown.time.unwrap_or(entry.time);
            let day = day_range(shown.column.date);
            let y_at = |minutes: u16| origin.y + grid.geometry.y_at(f32::from(minutes));
            if let Some(marked) = staffing_marks::marked(conflicts, (&time, &day), rect, y_at, false) {
                marked.paint(ui.painter(), rect, ui.visuals());
                below = marked.inset.top;
            }
        }
        studio_colors::fill(studio.color, ui.visuals().dark_mode)
    } else {
        ui.painter()
            .rect_filled(rect, BLOCK_CORNER, selection_fill(ui.visuals()));
        ui.visuals().hyperlink_color
    };
    time_tag(ui, rect, below, tag, &format::time_span(start, end));
    if let Some(cursor) = drag.cursor() {
        ui.ctx().set_cursor_icon(cursor);
    }
}

/// The time of a dragged range or entry at the top left of its `rect`, `below` pt lower (under its top bar), on a tag
/// filled `fill`: readable where the rect is shorter than a line of text. It stays inside the visible part of the grid
/// when the rect reaches out of it.
fn time_tag(ui: &egui::Ui, rect: Rect, below: f32, fill: Color32, text: &str) {
    let galley = WidgetText::from(text).into_galley(ui, None, f32::INFINITY, TextStyle::Small);
    let size = galley.size() + 2.0 * TEXT_PADDING;
    let visible = ui.clip_rect().y_range();
    let top = (rect.top() + below).min(visible.max - size.y).max(visible.min);
    let tag = Rect::from_min_size(egui::pos2(rect.left(), top), size);
    ui.painter().rect_filled(tag, BLOCK_CORNER, fill);
    ui.painter().galley(tag.min + TEXT_PADDING, galley, contrast_mark(fill));
}
