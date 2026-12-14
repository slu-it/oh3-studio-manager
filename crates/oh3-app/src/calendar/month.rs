//! The month view: where its cells and chips go (pure geometry and ordering), and painting it.

use egui::accesskit::Role;
use egui::{Align2, Rect, Sense, Stroke, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2, vec2};
use jiff::civil::{Date, Weekday};
use oh3_core::{Booking, BookingId, CalendarView, MonthWeeks, Studio, StudioId};
use rust_i18n::t;

use super::block::{self, stripe_clip, stripe_color, stripes};
use super::grid::{Column, column_bookings};
use super::{CalendarData, format};
use crate::studio_colors::{self, contrast_mark};
use crate::style::{
    BLOCK_CORNER, MONTH_CELL_PADDING, MONTH_CHIP_GAP, MONTH_CHIP_HEIGHT, MONTH_HEADER_HEIGHT, MONTH_NUMBER_CIRCLE,
    MONTH_NUMBER_ROW, STRIPE_SPACING, STRIPE_WIDTH, keep_focus_in_view,
};

/// Days in a row of the grid.
pub(crate) const COLUMNS: usize = 7;
/// Weeks in the grid: `CalendarView::days` gives 42 days.
pub(crate) const ROWS: usize = 6;

/// A cell count or index as a coordinate factor; the grid has 42 cells.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The height of one week's row when `weeks` weeks fill a body `body_height` tall.
pub(crate) fn row_height(body_height: f32, weeks: MonthWeeks) -> f32 {
    body_height / f32::from(weeks.weeks())
}

/// The content's height: all six weeks.
pub(crate) fn content_height(row_height: f32) -> f32 {
    row_height * as_f32(ROWS)
}

/// Cell `index` (0 to 41, row by row from the Monday on or before the 1st) of a grid `width` wide, from the content's
/// top left corner.
pub(crate) fn cell_rect(index: usize, width: f32, row_height: f32) -> Rect {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    let cell_width = width / as_f32(COLUMNS);
    Rect::from_min_size(
        pos2(cell_width * as_f32(column), row_height * as_f32(row)),
        vec2(cell_width, row_height),
    )
}

/// How many chip lines fit below the day number in a cell `cell_height` tall.
pub(crate) fn capacity(cell_height: f32) -> usize {
    let free = cell_height - MONTH_NUMBER_ROW - MONTH_CELL_PADDING + MONTH_CHIP_GAP;
    // The gap after the last chip is not needed: a line is a chip plus the gap before it, one more gap is free.
    let lines = (free / (MONTH_CHIP_HEIGHT + MONTH_CHIP_GAP)).floor();
    // A whole number from zero up, below a few hundred: the cast loses nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        lines.max(0.0) as usize
    }
}

/// How a day's `total` chips are shown in a cell: this many chips, then, when some are left, a line "+N more".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fit {
    pub(crate) shown: usize,
    pub(crate) more: usize,
}

/// What a cell `cell_height` tall shows of `total` chips: all when they fit, else as many as leave one line for "+N".
pub(crate) fn fit(total: usize, cell_height: f32) -> Fit {
    let room = capacity(cell_height);
    if total <= room {
        return Fit { shown: total, more: 0 };
    }
    let shown = room.saturating_sub(1);
    Fit {
        shown,
        more: total - shown,
    }
}

/// Whether `date` lies outside the month `(year, month)` the view shows.
pub(crate) fn is_other_month(date: Date, month: (i16, i8)) -> bool {
    (date.year(), date.month()) != month
}

/// A booking touching a day with the minutes of the day it covers.
pub(crate) type Touching<'a> = (&'a Booking, u16, u16);

/// Orders a day's chips: by start (on this day), then the studio's place in the sidebar, then id.
pub(crate) fn sort_chips(chips: &mut [Touching<'_>], studios: &[Studio]) {
    let place = |booking: &Booking| studios.iter().position(|studio| studio.id == booking.studio);
    chips.sort_by_key(|&(booking, start, _)| (start, place(booking), booking.id));
}

/// What the month view draws in a frame.
#[derive(Debug)]
pub(crate) struct MonthGrid<'a> {
    pub(crate) view: CalendarView,
    pub(crate) weeks: MonthWeeks,
    pub(crate) data: &'a CalendarData<'a>,
    /// The studio whose bookings are shown; `None`: every studio's.
    pub(crate) studio: Option<StudioId>,
    pub(crate) today: Date,
    /// What the body says instead of the chips: there is no studio, or none is selected.
    pub(crate) hint: Option<&'a str>,
    /// Scroll to the top in this frame (another month, mode or scope).
    pub(crate) to_top: bool,
}

/// What the month view reports after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct MonthOutput {
    /// The booking whose chip was clicked.
    pub(crate) clicked: Option<BookingId>,
    /// The day whose cell, or whose "+N" line, was clicked.
    pub(crate) day: Option<Date>,
}

/// Draws the month filling the rest of `ui`: the weekday header row, then the 42 days in a vertically scrolling area
/// of `grid.weeks` weeks to the viewport's height.
pub(crate) fn show(ui: &mut egui::Ui, grid: &MonthGrid<'_>) -> MonthOutput {
    weekday_header(ui);
    let mut output = MonthOutput::default();
    let mut area = egui::ScrollArea::vertical()
        .id_salt("calendar month")
        .auto_shrink(false);
    if grid.to_top {
        area = area.vertical_scroll_offset(0.0);
    }
    area.show(ui, |ui| {
        let height = row_height(ui.available_height(), grid.weeks);
        let (content, _) = ui.allocate_exact_size(vec2(ui.available_width(), content_height(height)), Sense::hover());
        for (index, date) in grid.view.days().into_iter().enumerate() {
            let cell = cell_rect(index, content.width(), height).translate(content.min.to_vec2());
            cell_at(ui, grid, date, cell, &mut output);
        }
        if let Some(hint) = grid.hint {
            let text = egui::RichText::new(hint).color(ui.visuals().widgets.inactive.text_color());
            ui.put(ui.clip_rect(), egui::Label::new(text));
        }
    });
    output
}

/// The weekday names, Monday to Sunday, over the columns; each a label for screen readers.
fn weekday_header(ui: &mut egui::Ui) {
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), MONTH_HEADER_HEIGHT), Sense::hover());
    let color = ui.visuals().widgets.inactive.text_color();
    let week = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    for (column, day) in week.into_iter().enumerate() {
        let cell = cell_rect(column, strip.width(), strip.height()).translate(strip.min.to_vec2());
        let text = format::weekday_short(day);
        let response = ui.interact(cell, ui.scope_id().with(("month weekday", column)), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
        ui.painter().text(
            cell.center(),
            Align2::CENTER_CENTER,
            &text,
            TextStyle::Body.resolve(ui.style()),
            color,
        );
    }
}

/// One day's cell: a button of its own with the day number and the chips on top of it.
fn cell_at(ui: &egui::Ui, grid: &MonthGrid<'_>, date: Date, cell: Rect, output: &mut MonthOutput) {
    let mut chips = column_bookings(
        Column {
            date,
            studio: grid.studio,
        },
        grid.data,
    );
    sort_chips(&mut chips, grid.data.studios);
    let day = format::day_label(date);
    let response = ui.interact(cell, ui.scope_id().with(("month cell", date)), Sense::click());
    response.widget_info(|| {
        let label = match chips.len() {
            0 => t!("calendar.cell_empty", day = day),
            1 => t!("calendar.cell_one", day = day),
            count => t!("calendar.cell", day = day, count = count),
        };
        WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label)
    });
    keep_focus_in_view(&response);
    if response.clicked() {
        output.day = Some(date);
    }
    if !ui.is_rect_visible(cell) {
        return;
    }
    let visuals = ui.visuals();
    let painter = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
    painter.rect_stroke(
        cell,
        0.0,
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        painter.rect_stroke(cell, 0.0, visuals.selection.stroke, egui::StrokeKind::Inside);
    }
    paint_number(
        ui,
        &painter,
        date,
        cell,
        date == grid.today,
        is_other_month(date, grid.view.month()),
    );
    let Fit { shown, more } = fit(chips.len(), cell.height());
    for (line, &(booking, start, end)) in chips.iter().enumerate().take(shown) {
        let rect = line_rect(cell, line);
        if let Some(id) = chip(ui, rect, date, grid, booking, (start, end)) {
            output.clicked = Some(id);
        }
    }
    if more > 0 {
        let (rect, align) = more_line(cell, shown);
        let text = t!("calendar.more", count = more);
        let response = ui.interact(rect, ui.scope_id().with(("month more", date)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &text));
        keep_focus_in_view(&response);
        let x = if align == Align2::RIGHT_CENTER {
            rect.right()
        } else {
            rect.left() + MONTH_CELL_PADDING
        };
        painter.text(
            pos2(x, rect.center().y),
            align,
            &text,
            TextStyle::Small.resolve(ui.style()),
            visuals.hyperlink_color,
        );
        if response.clicked() {
            output.day = Some(date);
        }
    }
}

/// Where the "+N more" line goes in `cell` after `shown` chips, and how its text aligns in it: on the line after the
/// last chip, or, when the cell is too short for any chip line, right of the day number so it stays in the cell.
fn more_line(cell: Rect, shown: usize) -> (Rect, Align2) {
    if shown == 0 && capacity(cell.height()) == 0 {
        let top = cell.top();
        let rect = Rect::from_min_max(
            pos2(cell.left() + MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE, top),
            pos2(
                cell.right() - MONTH_CELL_PADDING,
                (top + MONTH_NUMBER_ROW).min(cell.bottom()),
            ),
        );
        (rect, Align2::RIGHT_CENTER)
    } else {
        (line_rect(cell, shown), Align2::LEFT_CENTER)
    }
}

/// The chip line `line` (from 0) of `cell`.
fn line_rect(cell: Rect, line: usize) -> Rect {
    let top = cell.top() + MONTH_NUMBER_ROW + as_f32(line) * (MONTH_CHIP_HEIGHT + MONTH_CHIP_GAP);
    Rect::from_min_max(
        pos2(cell.left() + MONTH_CELL_PADDING, top),
        pos2(cell.right() - MONTH_CELL_PADDING, top + MONTH_CHIP_HEIGHT),
    )
}

/// The day number at the cell's top left: weak outside the month, on an accent circle for today.
fn paint_number(ui: &egui::Ui, painter: &egui::Painter, date: Date, cell: Rect, today: bool, other_month: bool) {
    let visuals = ui.visuals();
    let center = cell.min
        + vec2(
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
            MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE / 2.0,
        );
    let color = if today {
        painter.circle_filled(center, MONTH_NUMBER_CIRCLE / 2.0, visuals.selection.bg_fill);
        visuals.selection.stroke.color
    } else if other_month {
        visuals.weak_text_color()
    } else {
        visuals.text_color()
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        date.day().to_string(),
        TextStyle::Body.resolve(ui.style()),
        color,
    );
}

/// One booking's chip in `rect`: a button with the studio's colour, the stripes of a striped type, and "10:00 Title"
/// in one row of small text. Returns the booking when it was clicked.
fn chip(
    ui: &egui::Ui,
    rect: Rect,
    date: Date,
    grid: &MonthGrid<'_>,
    booking: &Booking,
    (start, end): (u16, u16),
) -> Option<BookingId> {
    let studio = grid.data.studios.iter().find(|studio| studio.id == booking.studio)?;
    let kind = booking
        .kind
        .and_then(|kind| grid.data.booking_types.iter().find(|known| known.id == kind));
    let main = block::main_text(&booking.details);
    let response = ui.interact(
        rect,
        ui.scope_id().with(("month chip", booking.id, date)),
        Sense::click(),
    );
    response.widget_info(|| {
        let label = t!(
            "calendar.month_chip",
            time = format::time_span(start, end),
            text = main.map_or_else(|| t!("calendar.booking").into_owned(), str::to_owned),
            studio = studio.name.as_str()
        );
        WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label)
    });
    keep_focus_in_view(&response);
    let fill = studio_colors::fill(studio.color, ui.visuals().dark_mode);
    let mark = contrast_mark(fill);
    let painter = ui.painter();
    painter.rect_filled(rect, BLOCK_CORNER, fill);
    if kind.is_some_and(|kind| kind.striped) {
        let clip = stripe_clip(rect, BLOCK_CORNER, STRIPE_WIDTH);
        let stripes_painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
        let stroke = Stroke::new(STRIPE_WIDTH, stripe_color(fill, mark));
        for segment in stripes(clip, STRIPE_SPACING) {
            stripes_painter.line_segment(segment, stroke);
        }
    }
    let text = chip_text(start, main);
    let inner = rect.shrink2(block::TEXT_PADDING);
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        inner.width().max(0.0),
        TextStyle::Small,
    );
    let at = pos2(inner.left(), rect.center().y - galley.size().y / 2.0);
    painter
        .with_clip_rect(rect.intersect(painter.clip_rect()))
        .galley(at, galley, mark);
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            BLOCK_CORNER,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Outside,
        );
    }
    response.clicked().then_some(booking.id)
}

/// A chip's text: the start and the title, else the customer's name, else the start alone.
fn chip_text(start: u16, main: Option<&str>) -> String {
    let time = format::clock(start);
    main.map_or(time.clone(), |main| format!("{time} {main}"))
}

#[cfg(test)]
mod tests;
