//! One row of a table: a button over its cells.

use std::fmt::Debug;
use std::hash::Hash;

use egui::accesskit::Role;
use egui::{Align2, Color32, Id, Rangef, Rect, Sense, TextStyle, WidgetInfo, pos2, vec2};

use super::layout::icons_width;
use super::{Cell, RowLabels, text_line};
use crate::style::{HIGHLIGHT_INSET, TABLE_CELL_PADDING, keep_focus_in_view, leading_slot};
use crate::widgets::list_row::{IconRects, RowAction, edit_and_delete, highlight};

/// Draws the row with the id `id` over `rect`: `cells` in the columns `shown` and, if it has `labels`, the pencil and the
/// trash with these names. Returns what the user did with it.
pub(super) fn show<C: Hash + Debug>(
    ui: &egui::Ui,
    id: Id,
    rect: Rect,
    shown: &[(C, Rangef)],
    cells: &[Cell],
    labels: Option<&RowLabels>,
) -> Option<RowAction> {
    let icons_left = rect.right() - icons_width(labels.is_some());
    let open_area = Rect::from_min_max(rect.min, pos2(icons_left, rect.bottom()));
    let response = ui.interact(open_area, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name(cells)));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        highlight(ui, &response, open_area.shrink2(HIGHLIGHT_INSET));
        let text_color = ui.style().interact(&response).text_color();
        let weak_color = ui.visuals().weak_text_color();
        for ((column, x), cell) in shown.iter().zip(cells) {
            let x = (rect.left() + x.min)..=(rect.left() + x.max);
            let color = if cell.weak { weak_color } else { text_color };
            paint_cell(
                ui,
                id.with(("cell", column)),
                cell,
                color,
                Rect::from_x_y_ranges(x, rect.y_range()),
            );
        }
    }
    let opened = response.clicked().then_some(RowAction::Open);
    let Some(RowLabels { edit, delete }) = labels else {
        return opened;
    };
    let icons = IconRects::ending_at(rect.right(), rect);
    edit_and_delete(ui, id, icons, edit, delete).or(opened)
}

/// The accessible name of a row: what its cells say, an icon's name before the text.
fn name(cells: &[Cell]) -> String {
    let parts: Vec<&str> = cells
        .iter()
        .flat_map(|cell| {
            let icon = cell.icon.as_ref().map_or("", |icon| icon.name.as_str());
            [icon, cell.text.as_str()]
        })
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(", ")
}

/// `cell` over `rect`, in `color`: its icon, if it has one, and its text.
fn paint_cell(ui: &egui::Ui, id: Id, cell: &Cell, color: Color32, rect: Rect) {
    let mut rect = rect.shrink2(vec2(TABLE_CELL_PADDING, 0.0));
    if let Some(icon) = cell.icon.as_ref().filter(|_| cell.text.is_empty()) {
        // An icon alone stands in the middle of its cell and says its name on hover.
        let font = TextStyle::Button.resolve(ui.style());
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, icon.glyph, font, color);
        ui.interact(rect, id, Sense::hover()).on_hover_text(&icon.name);
        return;
    }
    if let Some(icon) = &cell.icon {
        let (center, text_left) = leading_slot(ui, rect.left(), rect.center().y);
        let font = TextStyle::Button.resolve(ui.style());
        ui.painter()
            .text(center, Align2::CENTER_CENTER, icon.glyph, font, color);
        rect.min.x = text_left;
    }
    text_line(ui, id, &cell.text, color, rect);
}
