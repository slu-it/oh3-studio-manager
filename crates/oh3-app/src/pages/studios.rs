//! The Studios page: an inset-grouped list (ADR 0009) with one row per studio in the confirmed order and an add row
//! last. A row opens the studio, a pencil edits it, a trash deletes it. The whole page, header included, scrolls.

use egui::accesskit::Role;
use egui::{Id, Rect, RichText, Sense, Stroke, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2, vec2};
use egui_phosphor::regular::{PENCIL_SIMPLE, PLUS, TRASH};
use oh3_core::{Navigation, Page, Studio};
use rust_i18n::t;

use crate::dialogs::Dialogs;
use crate::style::{BODY, MIN_TOUCH, ROW_HEIGHT, destructive, sidebar_fill};

/// Corner radius of the list's container: the segmented control's.
const CARD_CORNER: f32 = 10.0;
/// Corner radius of a hover highlight.
const HIGHLIGHT_CORNER: f32 = 8.0;
/// Gap between the container's edge and a name's hover highlight.
const HIGHLIGHT_INSET: egui::Vec2 = vec2(8.0, 2.0);
/// Space between the row's left edge and the text, and the separator's inset (as in iOS, it starts at the text).
const TEXT_INDENT: f32 = 16.0;
/// Width of an icon button's hit area; its height too.
const ICON_SIZE: f32 = MIN_TOUCH;
/// Width reserved at the row's right end for the drag grip (a later package draws it).
const GRIP_WIDTH: f32 = MIN_TOUCH;

/// What the user did with a studio row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAction {
    Open,
    Edit,
    Delete,
}

/// The parts of a studio row, from its rectangle.
#[derive(Debug, Clone, Copy)]
struct Parts {
    /// The clickable name area: from the left edge up to the first icon button.
    name: Rect,
    edit: Rect,
    delete: Rect,
}

impl Parts {
    fn of(row: Rect) -> Self {
        let delete_right = row.right() - GRIP_WIDTH;
        let edit_right = delete_right - ICON_SIZE;
        let button = |right: f32| {
            Rect::from_center_size(
                pos2(right - ICON_SIZE / 2.0, row.center().y),
                vec2(ICON_SIZE, ICON_SIZE),
            )
        };
        Self {
            name: Rect::from_min_max(row.min, pos2(edit_right - ICON_SIZE, row.bottom())),
            edit: button(edit_right),
            delete: button(delete_right),
        }
    }
}

pub(crate) fn show(ui: &mut egui::Ui, studios: &[Studio], navigation: &mut Navigation, dialogs: &mut Dialogs) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        super::header(ui, &t!("nav.studios"), |_| {});
        if studios.is_empty() {
            ui.label(RichText::new(t!("studio.empty")).weak());
            ui.add_space(ui.spacing().item_spacing.y);
        }
        let rows = studios.len() + 1;
        let (card, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT * as_f32(rows)), Sense::hover());
        if ui.is_rect_visible(card) {
            ui.painter().rect_filled(card, CARD_CORNER, sidebar_fill(ui.visuals()));
        }
        for (index, studio) in studios.iter().enumerate() {
            let row = row_rect(card, index);
            match studio_row(ui, studio, row) {
                Some(RowAction::Open) => navigation.go(Page::Studio(studio.id)),
                Some(RowAction::Edit) => dialogs.open_edit(studio),
                Some(RowAction::Delete) => dialogs.ask_delete(studio),
                None => {}
            }
            separator(ui, row);
        }
        if add_row(ui, row_rect(card, studios.len())) {
            dialogs.open_new();
        }
    });
}

/// A row count or index as a coordinate factor; nobody has 65 535 studios.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The `index`th row of `card`.
fn row_rect(card: Rect, index: usize) -> Rect {
    let top = card.top() + ROW_HEIGHT * as_f32(index);
    Rect::from_min_size(pos2(card.left(), top), vec2(card.width(), ROW_HEIGHT))
}

/// The line under `row`, starting at the text.
fn separator(ui: &egui::Ui, row: Rect) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let y = row.bottom() - stroke.width / 2.0;
    ui.painter().hline(
        (row.left() + TEXT_INDENT)..=row.right(),
        y,
        Stroke::new(stroke.width, stroke.color),
    );
}

/// One studio's row; returns what the user did with it.
fn studio_row(ui: &mut egui::Ui, studio: &Studio, row: Rect) -> Option<RowAction> {
    let parts = Parts::of(row);
    let id = ui.scope_id().with(("studio row", studio.id));
    let name = studio.name.as_str();
    let mut action = None;
    if name_area(ui, id, parts.name, name) {
        action = Some(RowAction::Open);
    }
    let edit = t!("studio.edit_label", name = name);
    if icon_button(ui, id.with("edit"), parts.edit, PENCIL_SIMPLE, None, &edit) {
        action = Some(RowAction::Edit);
    }
    let delete = t!("studio.delete_label", name = name);
    let red = destructive(ui.visuals());
    if icon_button(ui, id.with("delete"), parts.delete, TRASH, Some(red), &delete) {
        action = Some(RowAction::Delete);
    }
    action
}

/// The studio's name as a button over `rect`, truncated with "…"; returns whether it was activated.
fn name_area(ui: &egui::Ui, id: Id, rect: Rect, name: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        let width = (rect.width() - 2.0 * TEXT_INDENT).max(0.0);
        let galley = WidgetText::from(name).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter()
            .galley(pos2(rect.left() + TEXT_INDENT, top), galley, visuals.text_color());
    }
    response.clicked()
}

/// A square icon button over `rect` in `color` (the text colour when `None`) named `label`; returns whether it was
/// clicked.
fn icon_button(ui: &egui::Ui, id: Id, rect: Rect, icon: &str, color: Option<egui::Color32>, label: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(BODY),
            color.unwrap_or_else(|| visuals.text_color()),
        );
    }
    response.clicked()
}

/// The last row: a plus and "Add studio" in the accent colour; returns whether it was clicked.
fn add_row(ui: &egui::Ui, row: Rect) -> bool {
    let text = t!("studio.add");
    let id = ui.scope_id().with("add studio");
    let response = ui.interact(row, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &*text));
    if ui.is_rect_visible(row) {
        if response.hovered() || response.has_focus() {
            let hover = ui.style().interact(&response).weak_bg_fill;
            ui.painter()
                .rect_filled(row.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, hover);
        }
        let shown = format!("{PLUS}  {text}");
        let width = (row.width() - 2.0 * TEXT_INDENT).max(0.0);
        let galley = WidgetText::from(shown).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = row.center().y - galley.size().y / 2.0;
        ui.painter().galley(
            pos2(row.left() + TEXT_INDENT, top),
            galley,
            ui.visuals().hyperlink_color,
        );
    }
    response.clicked()
}

#[cfg(test)]
mod tests;
