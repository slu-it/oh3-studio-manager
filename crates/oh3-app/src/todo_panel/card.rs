//! A booking's card in the to-do panel: its size, its lines, its accessible name.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Galley, Id, Response, Sense, StrokeKind, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2};
use jiff::civil::Date;
use oh3_core::BookingSummary;
use rust_i18n::t;

use crate::style::CARD_PADDING;
use oh3_ui::directory::Directory;
use oh3_ui::format;
use oh3_ui::style::{CARD_CORNER, MIN_TOUCH, keep_focus_in_view};
use oh3_ui::{booking_status, names};

/// Gap between a card's lines.
pub(super) const LINE_GAP: f32 = 2.0;
/// Gap between the status icon and the date in a card's first line.
pub(super) const ICON_GAP: f32 = 6.0;

/// The card of the booking `summary` as wide as `ui`: its status icon and day (in the warning colour when overdue by
/// `today`), its customer and its title (the line left out when there is none), each cut with "…". One button for screen
/// readers; its id is made from the booking. Its height comes from its number of lines of `row` points, so that a card
/// far from the view takes its room without its texts: `None` for a card more than two of its heights from the view,
/// which the list cannot be scrolled or tabbed to at once.
pub(super) fn card(
    ui: &mut Ui,
    summary: &BookingSummary,
    directory: &Directory,
    today: Date,
    row: f32,
) -> Option<Response> {
    let booking = &summary.booking;
    let title = booking.details.title();
    let lines: u8 = if title.is_empty() { 2 } else { 3 };
    let text_height = f32::from(lines) * row + f32::from(lines - 1) * LINE_GAP;
    let height = (text_height + 2.0 * CARD_PADDING).max(MIN_TOUCH);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.clip_rect().expand2(vec2(0.0, 2.0 * height)).intersects(rect) {
        return None;
    }
    let response = ui.interact(rect, Id::unique(("unpaid_card", booking.id)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), card_name(summary, directory, today)));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        paint_card(ui, &response, summary, directory, today);
    }
    Some(response)
}

/// Paints the card of `summary` over `response`'s rect.
fn paint_card(ui: &Ui, response: &Response, summary: &BookingSummary, directory: &Directory, today: Date) {
    let booking = &summary.booking;
    let rect = response.rect;
    let inner = (rect.width() - 2.0 * CARD_PADDING).max(0.0);
    let icon = line(ui, booking_status::glyph(booking.status), f32::INFINITY);
    let day = line(
        ui,
        &format::table_day(booking.day),
        (inner - icon.size().x - ICON_GAP).max(0.0),
    );
    let customer = line(ui, &names::name_of(directory, Some(booking.customer)), inner);
    let title = booking.details.title();
    let title = (!title.is_empty()).then(|| line(ui, title, inner));
    let visuals = ui.visuals();
    let fill = if response.hovered() || response.has_focus() {
        ui.style().interact(response).weak_bg_fill
    } else {
        visuals.panel_fill
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CARD_CORNER, fill);
    if response.has_focus() {
        painter.rect_stroke(rect, CARD_CORNER, visuals.selection.stroke, StrokeKind::Inside);
    }
    let text = visuals.text_color();
    let day_color = if oh3_core::is_overdue(booking.day, today) {
        visuals.warn_fg_color
    } else {
        text
    };
    let mut top = rect.top() + CARD_PADDING;
    let left = rect.left() + CARD_PADDING;
    let first = icon.size().y.max(day.size().y);
    // Both in body text: the icon font's rows are as tall as the text font's.
    let day_left = left + icon.size().x + ICON_GAP;
    painter.galley(pos2(left, top), icon, text);
    painter.galley(pos2(day_left, top), day, day_color);
    top += first + LINE_GAP;
    let below = top + customer.size().y + LINE_GAP;
    painter.galley(pos2(left, top), customer, text);
    if let Some(title) = title {
        painter.galley(pos2(left, below), title, visuals.weak_text_color());
    }
}

/// The height of a card's line: a laid-out row of body text, which egui rounds to whole pixels.
pub(super) fn row_height(ui: &Ui) -> f32 {
    line(ui, " ", f32::INFINITY).size().y
}

/// `text` on one line in body text, cut with "…" at `width`.
fn line(ui: &Ui, text: &str, width: f32) -> Arc<Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body)
}

/// A card's accessible name: "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting", the title left out when it is empty, and
/// ", Überfällig" at the end when the booking's day is before `today`.
pub(crate) fn card_name(summary: &BookingSummary, directory: &Directory, today: Date) -> String {
    let booking = &summary.booking;
    let mut parts = vec![
        booking_status::name(booking.status),
        format::table_day(booking.day),
        names::name_of(directory, Some(booking.customer)),
    ];
    let title = booking.details.title();
    if !title.is_empty() {
        parts.push(title.to_owned());
    }
    if oh3_core::is_overdue(booking.day, today) {
        parts.push(t!("todo.overdue").into_owned());
    }
    parts.join(", ")
}
