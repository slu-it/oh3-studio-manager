//! The to-do panel at the right of the Overview: one card per unpaid booking, earliest first, that opens it; it
//! collapses to a strip with the total of the lists and the headline turned to read upwards (ADR 0025, ADR 0017,
//! `docs/features/todo-panel.md`).

use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::epaint::TextShape;
use egui::{
    Align2, FontId, Frame, Galley, Id, Key, Label, Response, RichText, Sense, StrokeKind, TextStyle, TextWrapMode, Ui,
    WidgetInfo, WidgetText, pos2, vec2,
};
use egui_phosphor::regular::{CARET_LEFT, CARET_RIGHT};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{BookingId, BookingSummary};
use rust_i18n::t;

use crate::style::{CARD_PADDING, TODO_CARD_GAP, TODO_MARGIN, TODO_STRIP_WIDTH};
use oh3_calendar::until_next_minute;
use oh3_ui::directory::Directory;
use oh3_ui::format;
use oh3_ui::style::{
    BODY, CARD_CORNER, HIGHLIGHT_CORNER, ICON_HIGHLIGHT_GAP, MIN_TOUCH, SIDEBAR_WIDTH, keep_focus_in_view, sidebar_fill,
};
use oh3_ui::widgets::keys;
use oh3_ui::{booking_status, names};

/// Gap between a card's lines.
const LINE_GAP: f32 = 2.0;
/// Gap between the status icon and the date in a card's first line.
const ICON_GAP: f32 = 6.0;

/// Gap between the total (or the button, when no total shows) and the top end of the turned headline in the strip.
const TITLE_GAP: f32 = 8.0;

/// The id of the button that collapses the panel and opens it again: one for both, so that the keyboard focus stays on
/// it.
fn toggle_id() -> Id {
    Id::unique("unpaid_toggle")
}

/// Draws the panel at the right of `ui`, open or as the strip as `open` says, with a card for each booking of `ids` that
/// `directory` has, overdue by the day of `now`; the toggle flips `open`. As the strip it shows `total` under the button
/// and puts it in the button's name. Returns the booking whose card was clicked.
pub(crate) fn show(
    ui: &mut Ui,
    ids: &[BookingId],
    total: usize,
    directory: &Directory,
    now: Timestamp,
    open: &mut bool,
) -> Option<BookingId> {
    // Overdue follows the clock: a frame a minute at the latest, so that a card turns overdue at midnight.
    ui.ctx().request_repaint_after(until_next_minute(now));
    let today = oh3_core::local(now).0;
    let width = if *open { SIDEBAR_WIDTH } else { TODO_STRIP_WIDTH };
    let frame = Frame::side_top_panel(ui.style())
        .inner_margin(TODO_MARGIN)
        .fill(sidebar_fill(ui.visuals()));
    egui::Panel::right("unpaid")
        .resizable(false)
        .exact_size(width)
        .frame(frame)
        .show(ui, |ui| {
            if *open {
                list(ui, ids, directory, today, open)
            } else {
                strip(ui, total, open);
                None
            }
        })
        .inner
}

/// The open panel: the title row, then the cards or the text that none is unpaid. Returns the booking clicked.
fn list(ui: &mut Ui, ids: &[BookingId], directory: &Directory, today: Date, open: &mut bool) -> Option<BookingId> {
    ui.horizontal(|ui| {
        if toggle(ui, CARET_RIGHT, &t!("todo.collapse")) {
            *open = false;
        }
        ui.add(Label::new(RichText::new(t!("todo.title")).strong()).truncate());
    });
    if ids.is_empty() {
        ui.add(Label::new(RichText::new(t!("todo.unpaid_empty")).weak()).wrap());
        return None;
    }
    egui::ScrollArea::vertical()
        .id_salt("unpaid_cards")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = TODO_CARD_GAP;
            let row = row_height(ui);
            let mut opened = None;
            for id in ids {
                if let Some(summary) = directory.booking(*id)
                    && card(ui, summary, directory, today, row).is_some_and(|card| card.clicked())
                {
                    opened = Some(*id);
                }
            }
            opened
        })
        .inner
}

/// The collapsed panel: the button that opens it, under it the total of both lists, none at 0, and under that the
/// headline turned to read upwards. Both are painted, not labels: a screen reader hears the total in the button's name,
/// "Zu erledigen aufklappen, 3 offen".
fn strip(ui: &mut Ui, total: usize, open: &mut bool) {
    let mut name = t!("todo.expand").into_owned();
    if total > 0 {
        name = format!("{name}, {}", t!("todo.count", count = total));
    }
    if toggle(ui, CARET_LEFT, &name) {
        *open = true;
    }
    if total > 0 {
        let galley = WidgetText::from(RichText::new(total.to_string()).small()).into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Small,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
        let pos = pos2(rect.center().x - galley.size().x / 2.0, rect.top());
        ui.painter().galley(pos, galley, ui.visuals().text_color());
    }
    // The cursor stands one item spacing under the last thing allocated, the total or the button.
    let bottom = ui.cursor().top() - ui.spacing().item_spacing.y;
    let title = turned_title(ui, bottom + TITLE_GAP);
    ui.painter().add(title);
}

/// The headline in body text and the text colour turned by a quarter to read from bottom to top: its top end at `top`,
/// centred across `ui`'s width. epaint turns a text shape about its `pos`, the galley's top-left: the galley's box
/// (w wide, h tall) turned by -π/2 covers x from `pos.x` to `pos.x + h` and y from `pos.y - w` to `pos.y`.
fn turned_title(ui: &Ui, top: f32) -> TextShape {
    let galley = WidgetText::from(t!("todo.title").into_owned()).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    let size = galley.size();
    let pos = pos2(ui.max_rect().center().x - size.y / 2.0, top + size.x);
    TextShape::new(pos, galley, ui.visuals().text_color()).with_angle(-FRAC_PI_2)
}

/// The 44 × 44 button with `icon`, named `name` for screen readers; returns whether it was clicked, by the pointer or
/// by Space or Enter, but not in a frame with the repeat of a held Space or Enter while it has the focus: it keeps the
/// focus when it flips the panel, and the held key would flip it back.
fn toggle(ui: &mut Ui, icon: &str, name: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(MIN_TOUCH, MIN_TOUCH), Sense::hover());
    let response = ui.interact(rect, toggle_id(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            let highlight = rect.shrink(ICON_HIGHLIGHT_GAP);
            ui.painter()
                .rect_filled(highlight, HIGHLIGHT_CORNER, visuals.weak_bg_fill);
        }
        let font = FontId::proportional(BODY);
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, icon, font, visuals.text_color());
    }
    let held = response.has_focus()
        && ui.input(|input| keys::repeated(input, Key::Space) || keys::repeated(input, Key::Enter));
    response.clicked() && !held
}

/// The card of the booking `summary` as wide as `ui`: its status icon and day (in the warning colour when overdue by
/// `today`), its customer and its title (the line left out when there is none), each cut with "…". One button for screen
/// readers; its id is made from the booking. Its height comes from its number of lines of `row` points, so that a card
/// far from the view takes its room without its texts: `None` for a card more than two of its heights from the view,
/// which the list cannot be scrolled or tabbed to at once.
fn card(ui: &mut Ui, summary: &BookingSummary, directory: &Directory, today: Date, row: f32) -> Option<Response> {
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
fn row_height(ui: &Ui) -> f32 {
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

#[cfg(test)]
mod tests;
