//! The Overview's studio filter: a row of chips, one per studio, that show or hide the studio's entries.

use std::collections::HashSet;

use egui::accesskit::Role;
use egui::{Rect, Sense, Stroke, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2, vec2};
use oh3_core::{Studio, StudioId};

use crate::style::{FILTER_CHIP_HEIGHT, FILTER_CHIP_MAX_TEXT};
use oh3_ui::studio_colors;
use oh3_ui::style::{CALENDAR_DOT, FILTER_CHIP_GAP, FILTER_CHIP_PADDING};

/// Width of a hollow dot's ring.
const RING_WIDTH: f32 = 1.5;

/// Draws a chip per studio of `studios` in a row that wraps; a tap on a chip adds its studio to `hidden` or takes it
/// out.
pub(super) fn show(ui: &mut egui::Ui, studios: &[Studio], hidden: &mut HashSet<StudioId>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(FILTER_CHIP_GAP, FILTER_CHIP_GAP);
        for studio in studios {
            if chip(ui, studio, !hidden.contains(&studio.id)) && !hidden.remove(&studio.id) {
                hidden.insert(studio.id);
            }
        }
    });
}

/// One studio's chip: its dot and name, filled while `selected`, an outline with a hollow dot and weak text else.
/// Reports itself as a toggle button named by the studio. Returns whether it was tapped.
fn chip(ui: &mut egui::Ui, studio: &Studio, selected: bool) -> bool {
    let name = studio.name.as_str();
    let galley = WidgetText::from(name).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        FILTER_CHIP_MAX_TEXT
            .min(ui.available_width() - 2.0 * FILTER_CHIP_PADDING - CALENDAR_DOT - FILTER_CHIP_GAP)
            .max(0.0),
        TextStyle::Body,
    );
    let width = FILTER_CHIP_PADDING * 2.0 + CALENDAR_DOT + FILTER_CHIP_GAP + galley.size().x;
    let (rect, response) = ui.allocate_exact_size(vec2(width, FILTER_CHIP_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), selected, name));
    if ui.is_rect_visible(rect) {
        paint(ui, &response, rect, studio, selected, galley);
    }
    response.clicked()
}

/// Paints `studio`'s chip in `rect`.
fn paint(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: Rect,
    studio: &Studio,
    selected: bool,
    galley: std::sync::Arc<egui::Galley>,
) {
    let visuals = ui.visuals();
    let state = if response.hovered() {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let corner = FILTER_CHIP_HEIGHT / 2.0;
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, corner, state.weak_bg_fill);
    } else {
        let stroke = if response.hovered() {
            visuals.widgets.hovered.bg_stroke
        } else {
            visuals.widgets.noninteractive.bg_stroke
        };
        painter.rect_stroke(rect, corner, stroke, egui::StrokeKind::Inside);
    }
    if response.has_focus() {
        painter.rect_stroke(rect, corner, visuals.selection.stroke, egui::StrokeKind::Outside);
    }
    let center = pos2(rect.left() + FILTER_CHIP_PADDING + CALENDAR_DOT / 2.0, rect.center().y);
    let color = studio_colors::fill(studio.color, visuals.dark_mode);
    if selected {
        studio_colors::dot(painter, center, CALENDAR_DOT, color);
    } else {
        painter.circle_stroke(
            center,
            (CALENDAR_DOT - RING_WIDTH) / 2.0,
            Stroke::new(RING_WIDTH, color),
        );
    }
    let text_color = if selected {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    let at = pos2(
        rect.left() + FILTER_CHIP_PADDING + CALENDAR_DOT + FILTER_CHIP_GAP,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(at, galley, text_color);
}
