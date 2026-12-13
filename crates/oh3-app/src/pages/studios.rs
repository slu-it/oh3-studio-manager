//! The Studios page: an inset-grouped list (ADR 0009) with one row per studio in the confirmed order and an add row
//! last. A row opens the studio, a pencil edits it, a trash deletes it, dragging its grip moves it. The whole page,
//! header included, scrolls.

use egui::accesskit::Role;
use egui::{
    Color32, Id, Rect, Response, RichText, Sense, Stroke, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2, vec2,
};
use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};
use oh3_core::{Navigation, Page, Studio, StudioId};
use rust_i18n::t;

mod drag;

use drag::Drag;

use crate::dialogs::Dialogs;
use crate::studio_colors;
use crate::style::{
    BODY, CARD_CORNER, HIGHLIGHT_CORNER, HIGHLIGHT_INSET, ICON_HIGHLIGHT_GAP, MIN_TOUCH, ROW_HEIGHT, destructive,
    keep_focus_in_view, leading_slot, plus, sidebar_fill,
};

/// Space between the row's left edge and the text, and the separator's inset (as in iOS, it starts at the text).
const TEXT_INDENT: f32 = 16.0;
/// Width of an icon button's hit area; its height too.
const ICON_SIZE: f32 = MIN_TOUCH;
/// Width of the drag grip at the row's right end.
const GRIP_WIDTH: f32 = MIN_TOUCH;
/// Diameter of the colour dot before a studio's name.
const DOT: f32 = 12.0;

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
    /// The drag grip: the row's right end, `GRIP_WIDTH` wide and as tall as the row.
    grip: Rect,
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
            grip: Rect::from_min_max(pos2(delete_right, row.top()), row.max),
        }
    }
}

/// Draws the page; returns the new order of all studio ids when the user dropped a studio in a new place.
pub(crate) fn show(
    ui: &mut egui::Ui,
    studios: &[Studio],
    navigation: &mut Navigation,
    dialogs: &mut Dialogs,
) -> Option<Vec<StudioId>> {
    ui.scope(|ui| {
        // A solid scroll bar takes its own room right of the card; egui's default floating one lies over the grips.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                super::header(ui, &t!("nav.studios"), None, |_| {});
                if studios.is_empty() {
                    ui.label(RichText::new(t!("studio.empty")).weak());
                    ui.add_space(ui.spacing().item_spacing.y);
                }
                let rows = studios.len() + 1;
                let (card, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT * as_f32(rows)), Sense::hover());
                if ui.is_rect_visible(card) {
                    ui.painter().rect_filled(card, CARD_CORNER, sidebar_fill(ui.visuals()));
                }
                let mut drag = None;
                for (index, studio) in studios.iter().enumerate() {
                    let row = row_rect(card, index);
                    let (action, grip) = studio_row(ui, studio, row);
                    match action {
                        Some(RowAction::Open) => navigation.go(Page::Studio(studio.id)),
                        Some(RowAction::Edit) => dialogs.open_edit(studio),
                        Some(RowAction::Delete) => dialogs.ask_delete(studio),
                        None => {}
                    }
                    separator(ui, row);
                    if grip.dragged() || grip.drag_stopped() {
                        drag = Some(Drag { from: index, grip });
                    }
                }
                if add_row(ui, row_rect(card, studios.len())) {
                    dialogs.open_new();
                }
                let drag = drag?;
                if drag.interrupted(ui) {
                    ui.ctx().stop_dragging();
                    return None;
                }
                drag.paint_line(ui, card, studios.len());
                drag.dropped(ui, card, studios)
            })
            .inner
    })
    .inner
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

/// One studio's row; returns what the user did with it and its grip's response.
fn studio_row(ui: &mut egui::Ui, studio: &Studio, row: Rect) -> (Option<RowAction>, Response) {
    let parts = Parts::of(row);
    let id = ui.scope_id().with(("studio row", studio.id));
    let name = studio.name.as_str();
    let grip_id = id.with("grip");
    // While its grip is dragged the row stays in place, dimmed: filled like a hovered row, its name weak.
    let dimmed = ui.ctx().is_being_dragged(grip_id);
    if dimmed {
        let fill = ui.visuals().widgets.hovered.weak_bg_fill;
        ui.painter()
            .rect_filled(row.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, fill);
    }
    let mut action = None;
    let dot = studio_colors::fill(studio.color, ui.visuals().dark_mode);
    if name_area(ui, id, parts.name, name, dot, dimmed) {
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
    let grip = drag::grip(ui, grip_id, parts.grip, name);
    (action, grip)
}

/// The studio's colour dot (`dot`) and name as a button over `rect`, the name truncated with "…"; when `dimmed`, the
/// dot at half opacity and the name in the weak text colour. Returns whether it was activated.
fn name_area(ui: &egui::Ui, id: Id, rect: Rect, name: &str, dot: Color32, dimmed: bool) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        let (center, left) = leading_slot(ui, rect.left() + TEXT_INDENT, rect.center().y);
        let dot = if dimmed { dot.gamma_multiply(0.5) } else { dot };
        studio_colors::dot(ui.painter(), center, DOT, dot);
        let width = (rect.right() - TEXT_INDENT - left).max(0.0);
        let galley = WidgetText::from(name).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = rect.center().y - galley.size().y / 2.0;
        let color = if dimmed {
            ui.visuals().weak_text_color()
        } else {
            visuals.text_color()
        };
        ui.painter().galley(pos2(left, top), galley, color);
    }
    response.clicked()
}

/// A square icon button over `rect` in `color` (the text colour when `None`) named `label`; returns whether it was
/// clicked.
fn icon_button(ui: &egui::Ui, id: Id, rect: Rect, icon: &str, color: Option<egui::Color32>, label: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect.shrink(ICON_HIGHLIGHT_GAP), HIGHLIGHT_CORNER, visuals.weak_bg_fill);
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
    keep_focus_in_view(&response);
    if ui.is_rect_visible(row) {
        if response.hovered() || response.has_focus() {
            let hover = ui.style().interact(&response).weak_bg_fill;
            ui.painter()
                .rect_filled(row.shrink2(HIGHLIGHT_INSET), HIGHLIGHT_CORNER, hover);
        }
        let accent = ui.visuals().hyperlink_color;
        let (center, left) = leading_slot(ui, row.left() + TEXT_INDENT, row.center().y);
        plus(ui, center, accent);
        let width = (row.right() - TEXT_INDENT - left).max(0.0);
        let galley = WidgetText::from(&*text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
        let top = row.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(left, top), galley, accent);
    }
    response.clicked()
}

#[cfg(test)]
mod dot_tests;
#[cfg(test)]
mod drag_look_tests;
#[cfg(test)]
mod drag_support;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod tests;
