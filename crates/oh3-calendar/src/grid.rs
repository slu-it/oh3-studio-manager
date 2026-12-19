//! The day and week grid: where columns, hours and blocks go (pure geometry, in points from the content's top left
//! corner), and painting the grid with its sticky header row and time axis.

use egui::accesskit::Role;
use egui::{Align2, Pos2, Rect, Sense, Stroke, TextStyle, TextWrapMode, Vec2, WidgetInfo, WidgetText, pos2, vec2};
use jiff::civil::Date;
use oh3_core::{
    CORE_HOURS, CalendarEntry, CalendarMode, CalendarView, HourSpan, Planning, Quarter, StudioId, clip_to_range,
    day_range, floor_quarter,
};

use super::drag::Press;
use super::staffing_marks::Staffing;
use super::{CalendarAction, CalendarData, Scope, day_blocks};
use crate::style::{
    BLOCK_INSET, CALENDAR_HEADER_HEIGHT, MIN_HOUR_HEIGHT, NOW_DOT, NOW_LINE_WIDTH, TIME_AXIS_WIDTH, off_hours_fill,
};
use oh3_ui::format;
use oh3_ui::studio_colors;
use oh3_ui::style::{CALENDAR_DOT, DAY_EDGE};

/// Minutes in an hour, as a coordinate factor.
const MINUTES_PER_HOUR: f32 = 60.0;
/// The minute of the last start the grid offers, 23:59: its quarter is 23:45.
pub(super) const LAST_START_MINUTES: f32 = 1439.0;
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
    /// `min_column` wide (wider content scrolls sideways), and `span` hours in the body's height less the day's two
    /// edges, or fewer when an hour would be lower than `MIN_HOUR_HEIGHT`.
    pub(crate) fn new(viewport: Vec2, columns: usize, min_column: f32, span: HourSpan) -> Geometry {
        let column_width = if columns == 0 {
            0.0
        } else {
            ((viewport.x - TIME_AXIS_WIDTH) / as_f32(columns)).max(min_column)
        };
        Geometry {
            hour_height: span
                .hour_height(body_height(viewport.y) - 2.0 * DAY_EDGE)
                .max(MIN_HOUR_HEIGHT),
            column_width,
            columns,
            width: viewport.x.max(TIME_AXIS_WIDTH + column_width * as_f32(columns)),
        }
    }

    /// The content's size: as wide as [`Geometry::width`], the header row, the two edges and 24 hours tall.
    pub(crate) fn content_size(&self) -> Vec2 {
        vec2(self.width, self.y_at(DAY_HOURS * MINUTES_PER_HOUR) + DAY_EDGE)
    }

    /// Column `index` from the edge above 00:00 to the one below 24:00, below the header row.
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

    /// The column at `x`, or the first or last one when `x` is left or right of them; `None` without columns.
    pub(crate) fn nearest_column(&self, x: f32) -> Option<usize> {
        let last = self.columns.checked_sub(1)?;
        let beyond = if x < TIME_AXIS_WIDTH { 0 } else { last };
        Some(self.column_at(x).unwrap_or(beyond))
    }

    /// The y of `minutes` since midnight: below the header row and the edge above 00:00.
    pub(crate) fn y_at(&self, minutes: f32) -> f32 {
        CALENDAR_HEADER_HEIGHT + DAY_EDGE + minutes / MINUTES_PER_HOUR * self.hour_height
    }

    /// The minutes since midnight at `y`; the inverse of [`Geometry::y_at`]. A `y` inside the edge above 00:00 maps
    /// below 0, one inside the edge below 24:00 above 1440: callers that need a time of the day clamp.
    pub(crate) fn minutes_at(&self, y: f32) -> f32 {
        (y - CALENDAR_HEADER_HEIGHT - DAY_EDGE) / self.hour_height * MINUTES_PER_HOUR
    }

    /// The column and the quarter-hour slot at `pos` (from the content's top left corner): the quarter at or before
    /// the pointer, 00:00 to 23:45, so a click in an edge takes the first or the last. `None` on the time axis, right of
    /// the columns and in the header row.
    pub(crate) fn slot_at(&self, pos: Pos2) -> Option<(usize, Quarter)> {
        let column = self.column_at(pos.x)?;
        if pos.y < CALENDAR_HEADER_HEIGHT {
            return None;
        }
        Some((
            column,
            floor_quarter(self.minutes_at(pos.y).clamp(0.0, LAST_START_MINUTES)),
        ))
    }

    /// A block from `start` to `end` minutes in lane `lane` of `lanes` of `column`: the lane's share of the column's
    /// width, inset by `BLOCK_INSET` on every side.
    pub(crate) fn block_rect(&self, column: Rect, start: u16, end: u16, lane: usize, lanes: usize) -> Rect {
        let lane_width = column.width() / as_f32(lanes.max(1));
        let left = column.left() + lane_width * as_f32(lane);
        Rect::from_min_max(
            pos2(left, self.y_at(f32::from(start))),
            // A zero-length entry (the fall-back day's repeated hour) is drawn a minute long, as `lanes` places it.
            pos2(left + lane_width, self.y_at(f32::from(end.max(start + 1)))),
        )
        .shrink(BLOCK_INSET)
    }

    /// The y ranges outside the core hours: the content's top to their start, their end to the content's bottom (the
    /// edges are shaded like the hour next to them).
    pub(crate) fn shade_bands(&self) -> [(f32, f32); 2] {
        let (first, end) = CORE_HOURS;
        let hour_y = |hour: u8| self.y_at(f32::from(hour) * MINUTES_PER_HOUR);
        [
            (CALENDAR_HEADER_HEIGHT, hour_y(first)),
            (hour_y(end), self.content_size().y),
        ]
    }
}

/// The body's height (the viewport less the header row) in a viewport `viewport_height` tall.
pub(crate) fn body_height(viewport_height: f32) -> f32 {
    (viewport_height - CALENDAR_HEADER_HEIGHT).max(0.0)
}

/// The vertical scroll offset that puts `hour`'s line `DAY_EDGE` below the top of the body (as 00:00's is at offset 0),
/// within the scroll range.
pub(crate) fn offset_for_top(hour: f32, hour_height: f32, body_height: f32) -> f32 {
    offset_for_anchor(hour, DAY_EDGE, hour_height, body_height)
}

/// The hour at the middle of the body when it is scrolled to `offset`; the default top hour while no hour height is
/// known yet.
pub(crate) fn centre_hour(offset: f32, hour_height: f32, body_height: f32) -> f32 {
    super::zoom::hour_at(offset, hour_height, body_height / 2.0)
}

/// The vertical scroll offset that puts `hour` at the middle of the body, within the scroll range.
pub(crate) fn offset_for_centre(hour: f32, hour_height: f32, body_height: f32) -> f32 {
    offset_for_anchor(hour, body_height / 2.0, hour_height, body_height)
}

/// The vertical scroll offset that puts `hour` `from_top` points below the top of the body, within the scroll range.
pub(crate) fn offset_for_anchor(hour: f32, from_top: f32, hour_height: f32, body_height: f32) -> f32 {
    clamp_offset(hour * hour_height + DAY_EDGE - from_top, hour_height, body_height)
}

/// Whether the height `now` (an hour's or the body's) differs from the `last` frame's by more than rounding; a first
/// frame (no last height yet) is not a change.
pub(crate) fn height_changed(last: f32, now: f32) -> bool {
    last > 0.0 && (now - last).abs() > 0.01
}

/// `offset` within the scroll range of a day of `hour_height` hours in a body `body_height` tall.
fn clamp_offset(offset: f32, hour_height: f32, body_height: f32) -> f32 {
    offset.clamp(0.0, max_offset(hour_height, body_height))
}

/// The largest vertical scroll offset of a day of `hour_height` hours in a body `body_height` tall.
pub(crate) fn max_offset(hour_height: f32, body_height: f32) -> f32 {
    (DAY_HOURS * hour_height + 2.0 * DAY_EDGE - body_height).max(0.0)
}

/// A column count or index as a coordinate factor; a calendar never has anywhere near 65 535 columns.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// One column of the grid: a day, and the studio whose entries it holds (`None`: every studio's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Column {
    pub(crate) date: Date,
    pub(crate) studio: Option<StudioId>,
}

/// The columns of `scope` for `view`, left to right: a studio's day or week; all studios' week, a day per column; or
/// all studios' day, a studio per column in the user's order.
pub(crate) fn columns(scope: Scope, view: CalendarView, data: &CalendarData<'_>) -> Vec<Column> {
    match (scope, view.mode) {
        (Scope::Combined | Scope::Booking(_), CalendarMode::Day) => data
            .studios
            .iter()
            .filter(|studio| !data.is_hidden(studio.id))
            .map(|studio| Column {
                date: view.anchor,
                studio: Some(studio.id),
            })
            .collect(),
        (Scope::Combined | Scope::Booking(_), _) => view
            .days()
            .into_iter()
            .map(|date| Column { date, studio: None })
            .collect(),
        (Scope::Studio(id), _) => view
            .days()
            .into_iter()
            .map(|date| Column { date, studio: Some(id) })
            .collect(),
    }
}

/// The entries `column` holds, with the minutes of its day they cover: those of its studio (or of every studio
/// known), touching its day. Entries of studios not in the list are left out, and those of a cancelled booking
/// ([`CalendarData::shows`]).
pub(crate) fn column_entries<'a>(column: Column, data: &CalendarData<'a>) -> Vec<(&'a CalendarEntry, u16, u16)> {
    // The day's edges are converted once for the column, not once per entry.
    let day = day_range(column.date);
    data.entries
        .iter()
        .filter(|entry| column.studio.is_none_or(|studio| studio == entry.studio))
        .filter(|entry| !data.is_hidden(entry.studio))
        .filter(|entry| data.studios.iter().any(|studio| studio.id == entry.studio))
        .filter(|entry| data.shows(entry))
        .filter_map(|entry| clip_to_range(&entry.time, &day).map(|(start, end)| (entry, start, end)))
        .collect()
}

/// What the grid draws in a frame.
#[derive(Debug)]
pub(crate) struct Grid<'a> {
    pub(crate) geometry: Geometry,
    pub(crate) columns: &'a [Column],
    /// Whether the header row names the columns' studios (the combined Day view) instead of their days.
    pub(crate) studio_headers: bool,
    pub(crate) data: &'a CalendarData<'a>,
    /// Today and the minute of now on the Berlin wall clock: the now line.
    pub(crate) today: Date,
    pub(crate) now_minutes: u16,
    /// The number of people working and the break, for the staffing marks: `None` while they are not known. The
    /// conflicts are worked out in the frame, once the drag's target is (ADR 0018).
    pub(crate) planning: Option<Planning>,
    /// Where the grid's viewport is on the screen: the rest of the page.
    pub(crate) screen: Rect,
    /// What the body says instead of columns' content: there is no studio, or none is selected.
    pub(crate) hint: Option<&'a str>,
}

/// What the grid reports after a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GridOutput {
    /// What a click on a block or an empty slot, or a drag dropped in this frame, asks for.
    pub(crate) action: Option<CalendarAction>,
    /// The vertical scroll offset the grid was drawn at.
    pub(crate) offset: f32,
    /// Whether a block has just gained the keyboard focus.
    pub(crate) focused: bool,
}

/// Space between a header cell's or the time axis's edge and its text.
pub(super) const TEXT_GAP: f32 = 6.0;
/// How much fainter a half-hour line is than an hour line.
const HALF_HOUR_OPACITY: f32 = 0.5;

/// Draws `grid` filling the rest of `ui` in a scroll area, scrolled to `scroll_to` (a vertical offset) in this frame
/// only, with the header row and the time axis kept at the viewport's top and left edges. `press` is the
/// pointer's press across frames.
pub(crate) fn show(ui: &mut egui::Ui, grid: &Grid<'_>, scroll_to: Option<f32>, press: &mut Press) -> GridOutput {
    const SALT: &str = "calendar grid";
    let mut area = egui::ScrollArea::both().id_salt(SALT).auto_shrink(false);
    // The scroll area names its bars (which lie over the body's edges) by the axis.
    let area_id = ui.make_persistent_id(egui::IdSalt::new(SALT));
    let on_a_bar = |ctx: &egui::Context, pos: Pos2| {
        [0usize, 1]
            .iter()
            .filter_map(|axis| ctx.read_response(area_id.with(axis)))
            .any(|bar| bar.interact_rect.contains(pos))
    };
    if let Some(offset) = scroll_to {
        area = area.vertical_scroll_offset(offset);
    }
    area.show_viewport(ui, |ui, viewport| {
        let origin = ui.min_rect().min;
        ui.set_min_size(grid.geometry.content_size());
        // The viewport on the screen, and its parts: the body right of the axis and below the header row. Taken from
        // the page, not from the scrolled origin, so the sticky parts do not move by rounding while scrolling.
        let screen = Rect::from_min_size(grid.screen.min, viewport.size());
        let body = Rect::from_min_max(
            pos2(screen.left() + TIME_AXIS_WIDTH, screen.top() + CALENDAR_HEADER_HEIGHT),
            screen.max,
        );
        let to_screen = |rect: Rect| rect.translate(origin.to_vec2());
        let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(screen));
        body_ui.set_clip_rect(body.intersect(ui.clip_rect()));
        paint_body(&body_ui, grid, origin);
        // Before the blocks, so a block above a slot takes the press.
        let slots = slots(&body_ui, body);
        day_blocks::begin(&body_ui, grid, &slots, press);
        let pressed = press
            .origin
            .filter(|pos| body_ui.clip_rect().contains(*pos) && !on_a_bar(ui.ctx(), *pos));
        // The target of this frame comes first: the conflicts, the blocks and the preview all go by it.
        let aim = day_blocks::aim(&body_ui, grid, origin, press);
        let conflicts = day_blocks::conflicts(ui.ctx(), grid, aim.as_ref());
        let staffing = conflicts.as_deref().map(|conflicts| Staffing {
            conflicts,
            today: grid.today,
        });
        let blocks = day_blocks::blocks(&body_ui, grid, staffing, origin, pressed, press.drag());
        if let Some(pos) = pressed {
            press.on = blocks
                .pressed
                .or_else(|| day_blocks::slot(grid, pos - origin.to_vec2()));
        }
        let clicked = day_blocks::click(&body_ui, &slots, blocks.clicked, press);
        paint_now_line(&body_ui, grid, &to_screen);
        day_blocks::swipe(&body_ui, press);
        let dropped = day_blocks::follow(&body_ui, grid, staffing, origin, press, aim);
        ui.input(|input| press.settle(&input.events));
        header_row(ui, grid, screen, &to_screen);
        time_axis(ui, grid, screen, origin);
        if let Some(hint) = grid.hint {
            let text = egui::RichText::new(hint).color(ui.visuals().widgets.inactive.text_color());
            body_ui.put(body, egui::Label::new(text));
        }
        GridOutput {
            action: dropped.or(clicked),
            offset: viewport.min.y,
            focused: blocks.focused,
        }
    })
    .inner
}

/// The empty space of `body` (the visible part of the columns on the screen): a click or a drag on it starts a new
/// entry. Not focusable: the keyboard has New entry.
fn slots(ui: &egui::Ui, body: Rect) -> egui::Response {
    ui.interact(body, ui.scope_id().with("calendar slots"), Sense::CLICK | Sense::DRAG)
}

/// The shade outside the core hours, the hour and half-hour lines and the column separators.
fn paint_body(ui: &egui::Ui, grid: &Grid<'_>, origin: egui::Pos2) {
    let painter = ui.painter();
    let geometry = &grid.geometry;
    let (left, right) = (
        origin.x + TIME_AXIS_WIDTH,
        origin.x + TIME_AXIS_WIDTH + geometry.column_width * as_f32(geometry.columns),
    );
    let shade = off_hours_fill(ui.visuals());
    for (top, bottom) in geometry.shade_bands() {
        let band = Rect::from_min_max(pos2(left, origin.y + top), pos2(right, origin.y + bottom));
        painter.rect_filled(band, 0.0, shade);
    }
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let faint = Stroke::new(stroke.width, stroke.color.gamma_multiply(HALF_HOUR_OPACITY));
    let line_right = origin.x + geometry.width;
    for half_hour in 0..=48u16 {
        let y = origin.y + geometry.y_at(f32::from(half_hour) * 30.0);
        let stroke = if half_hour % 2 == 0 { stroke } else { faint };
        painter.hline(left..=line_right, y, stroke);
    }
    for index in 0..=geometry.columns {
        let x = origin.x + TIME_AXIS_WIDTH + geometry.column_width * as_f32(index);
        painter.vline(
            x,
            origin.y + CALENDAR_HEADER_HEIGHT..=origin.y + geometry.content_size().y,
            stroke,
        );
    }
}

/// The line at the current minute across today's columns, with a dot at each one's left end.
fn paint_now_line(ui: &egui::Ui, grid: &Grid<'_>, to_screen: &impl Fn(Rect) -> Rect) {
    let color = oh3_ui::style::destructive(ui.visuals());
    for (index, column) in grid.columns.iter().enumerate() {
        if column.date != grid.today {
            continue;
        }
        let rect = to_screen(grid.geometry.column_rect(index));
        let y = rect.top() + grid.geometry.y_at(f32::from(grid.now_minutes)) - CALENDAR_HEADER_HEIGHT;
        ui.painter()
            .hline(rect.left()..=rect.right(), y, Stroke::new(NOW_LINE_WIDTH, color));
        studio_colors::dot(ui.painter(), pos2(rect.left(), y), NOW_DOT, color);
    }
}

/// The header row at the viewport's top: a cell per column with its day (today in the accent colour) or, in the
/// combined Day view, its studio's dot and name. Each cell is a label for screen readers.
fn header_row(ui: &mut egui::Ui, grid: &Grid<'_>, screen: Rect, to_screen: &impl Fn(Rect) -> Rect) {
    let strip = Rect::from_min_max(
        pos2(screen.left() + TIME_AXIS_WIDTH, screen.top()),
        pos2(screen.right(), screen.top() + CALENDAR_HEADER_HEIGHT),
    );
    let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(screen));
    header_ui.set_clip_rect(strip.intersect(ui.clip_rect()));
    let visuals = ui.visuals().clone();
    header_ui.painter().rect_filled(strip, 0.0, visuals.panel_fill);
    header_ui.painter().hline(
        strip.x_range(),
        strip.bottom(),
        visuals.widgets.noninteractive.bg_stroke,
    );
    for (index, column) in grid.columns.iter().enumerate() {
        let column_rect = to_screen(grid.geometry.column_rect(index));
        let cell = Rect::from_x_y_ranges(column_rect.x_range(), strip.y_range());
        let studio = column
            .studio
            .filter(|_| grid.studio_headers)
            .and_then(|id| grid.data.studios.iter().find(|studio| studio.id == id));
        let (text, color, dot) = match studio {
            Some(studio) => (
                studio.name.as_str().to_owned(),
                visuals.widgets.inactive.text_color(),
                Some(studio_colors::fill(studio.color, visuals.dark_mode)),
            ),
            None if column.date == grid.today => (format::day_header(column.date), visuals.hyperlink_color, None),
            None => (
                format::day_header(column.date),
                visuals.widgets.inactive.text_color(),
                None,
            ),
        };
        let response = header_ui.interact(
            cell,
            header_ui.scope_id().with(("calendar header", index)),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
        // Out of view: named for screen readers, but nothing to lay out.
        if !header_ui.is_rect_visible(cell) {
            continue;
        }
        let mut left = cell.left() + TEXT_GAP;
        if let Some(fill) = dot {
            studio_colors::dot(
                header_ui.painter(),
                pos2(left + CALENDAR_DOT / 2.0, cell.center().y),
                CALENDAR_DOT,
                fill,
            );
            left += CALENDAR_DOT + TEXT_GAP;
        }
        let galley = WidgetText::from(text).into_galley(
            &header_ui,
            Some(TextWrapMode::Truncate),
            (cell.right() - TEXT_GAP - left).max(0.0),
            TextStyle::Body,
        );
        let top = cell.center().y - galley.size().y / 2.0;
        header_ui.painter().galley(pos2(left, top), galley, color);
    }
}

/// The time axis at the viewport's left edge: "00:00" to "23:00" centred on the hour lines (the edge above 00:00 leaves
/// room for the first).
fn time_axis(ui: &mut egui::Ui, grid: &Grid<'_>, screen: Rect, origin: egui::Pos2) {
    let visuals = ui.visuals().clone();
    let strip = Rect::from_min_max(
        pos2(screen.left(), screen.top() + CALENDAR_HEADER_HEIGHT),
        pos2(screen.left() + TIME_AXIS_WIDTH, screen.bottom()),
    );
    let painter = ui.painter().with_clip_rect(strip.intersect(ui.clip_rect()));
    painter.rect_filled(strip, 0.0, visuals.panel_fill);
    painter.vline(strip.right(), strip.y_range(), visuals.widgets.noninteractive.bg_stroke);
    let font = TextStyle::Small.resolve(ui.style());
    let row = ui.text_style_height(&TextStyle::Small);
    for hour in 0..24u8 {
        let y = origin.y + grid.geometry.y_at(f32::from(hour) * 60.0);
        // A label reaches at most a row above or below its line; out of view it is not laid out.
        let reach = Rect::from_x_y_ranges(strip.x_range(), y - row..=y + row);
        if !painter.clip_rect().intersects(reach) {
            continue;
        }
        painter.text(
            pos2(strip.right() - TEXT_GAP, y),
            Align2::RIGHT_CENTER,
            format::hour_label(hour),
            font.clone(),
            visuals.weak_text_color(),
        );
    }
    // The corner above the axis, left of the header row.
    let corner = Rect::from_min_max(screen.min, pos2(strip.right(), strip.top()));
    ui.painter()
        .with_clip_rect(corner.intersect(ui.clip_rect()))
        .rect_filled(corner, 0.0, visuals.panel_fill);
}

#[cfg(test)]
mod tests;
