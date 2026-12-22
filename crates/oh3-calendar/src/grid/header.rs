//! The grid's header row: each column's day or studio.

use egui::accesskit::Role;
use egui::{Rect, Sense, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2};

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
        // A studio's cell is not a day's: the toolbar says it there.
        let rest = studio.is_none() && grid.data.is_rest_day(column.date, grid.today);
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
        let galley = WidgetText::from(text).into_galley(
            &header_ui,
            Some(TextWrapMode::Truncate),
            (cell.right() - TEXT_GAP - left).max(0.0),
            TextStyle::Body,
        );
        let top = cell.center().y - galley.size().y / 2.0;
        let date_right = left + galley.size().x;
        header_ui.painter().galley(pos2(left, top), galley, color);
        if rest {
            let label = rest_day_label(&header_ui);
            if let Some(x) = label_x(date_right, label.size().x, cell.right()) {
                let top = cell.center().y - label.size().y / 2.0;
                header_ui
                    .painter()
                    .galley(pos2(x, top), label, visuals.weak_text_color());
            }
        }
    }
}

/// Where a label `width` wide starts after a date that ends at `date_right`, in a cell that ends at `cell_right`:
/// `None` when it does not fit whole, with the space the date keeps to the cell's edge.
pub(super) fn label_x(date_right: f32, width: f32, cell_right: f32) -> Option<f32> {
    let x = date_right + TEXT_GAP;
    (x + width <= cell_right - TEXT_GAP).then_some(x)
}
