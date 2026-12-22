//! The grid's header row: each column's day or studio.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Galley, Rect, Sense, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2};

use super::{Grid, TEXT_GAP};
use crate::style::{CALENDAR_HEADER_HEIGHT, TIME_AXIS_WIDTH};
use crate::{rest_day_label, rest_day_name};
use oh3_ui::format;
use oh3_ui::studio_colors;
use oh3_ui::style::CALENDAR_DOT;

/// The header row at the viewport's top: a cell per column with its day (today in the accent colour) or, in the
/// combined Day view, its studio's dot and name. Each cell is a label for screen readers.
pub(super) fn header_row(ui: &mut egui::Ui, grid: &Grid<'_>, screen: Rect, to_screen: &impl Fn(Rect) -> Rect) {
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
    // One place for every rest day of the row, so that a week never mixes both. A studio's cell is not a day's.
    let is_rest = |date| !grid.studio_headers && grid.data.is_rest_day(date, grid.today);
    let label = rest_day_label(&header_ui);
    let column_width = grid.geometry.column_width;
    // Measured uncut: a date too wide for its cell has no room after it either.
    let dates = grid.columns.iter().filter(|column| is_rest(column.date)).map(|column| {
        cell_text(&header_ui, format::day_header(column.date), f32::INFINITY)
            .size()
            .x
    });
    let place = label_place(dates, label.size().x, column_width);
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
        let rest = is_rest(column.date);
        let response = header_ui.interact(
            cell,
            header_ui.scope_id().with(("calendar header", index)),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, rest_day_name(&text, rest)));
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
        let date = cell_text(&header_ui, text, cell.right() - TEXT_GAP - left);
        let size = date.size();
        let under = rest && place == LabelPlace::Under;
        let lines = if under { size.y + label.size().y } else { size.y };
        let top = cell.center().y - lines / 2.0;
        header_ui.painter().galley(pos2(left, top), date, color);
        if rest {
            let at = match place {
                LabelPlace::Beside => Some(pos2(left + size.x + TEXT_GAP, cell.center().y - label.size().y / 2.0)),
                LabelPlace::Under => Some(pos2(left, top + size.y)),
                LabelPlace::Nowhere => None,
            };
            if let Some(at) = at {
                header_ui.painter().galley(at, label.clone(), visuals.weak_text_color());
            }
        }
    }
}

/// A header cell's text on one line, cut to `room`.
fn cell_text(ui: &egui::Ui, text: String, room: f32) -> Arc<Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), room.max(0.0), TextStyle::Body)
}

/// Where the rest days of a header row have their label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LabelPlace {
    /// After the date, on its line.
    Beside,
    /// On a second line, under the date.
    Under,
    /// Only screen readers are told.
    Nowhere,
}

/// Where a label `label` wide goes in the cells of columns `column` wide whose rest days have dates `dates` wide:
/// after the date when it fits there in each of them, else under it where it fits alone; each keeps `TEXT_GAP` to the
/// cell's edges.
pub(super) fn label_place(dates: impl IntoIterator<Item = f32>, label: f32, column: f32) -> LabelPlace {
    let room = column - 2.0 * TEXT_GAP;
    if dates.into_iter().all(|date| date + TEXT_GAP + label <= room) {
        LabelPlace::Beside
    } else if label <= room {
        LabelPlace::Under
    } else {
        LabelPlace::Nowhere
    }
}
