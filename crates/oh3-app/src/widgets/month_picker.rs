//! The month picker: a header with the month and its two arrows, the weekday row and six weeks of days. It serves the
//! booking sheet's date and the calendar toolbar's go-to-date; both show it in a popup below a button (`popup`).

use egui::accesskit::Role;
use egui::{Align2, Button, Label, Popup, PopupCloseBehavior, Rect, Response, RichText, Sense, Stroke, TextStyle, Ui};
use egui::{WidgetInfo, pos2, vec2};
use egui_phosphor::regular::{CARET_LEFT, CARET_RIGHT};
use jiff::ToSpan as _;
use jiff::civil::{Date, Weekday};
use oh3_core::{CalendarMode, CalendarView};
use rust_i18n::t;

use crate::calendar::format;
use crate::style::MIN_TOUCH;

/// Days in a week row.
const COLUMNS: u8 = 7;
/// Week rows: `CalendarView::days` of the month mode gives 42 days.
const ROWS: u8 = 6;
/// The weekdays in the order of the columns.
const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];
/// Space between the days.
const GAP: f32 = 2.0;
/// Width of the picker: seven touch targets and the gaps between them.
const WIDTH: f32 = MIN_TOUCH * 7.0 + GAP * 6.0;
/// Width of the ring of today and the fill of the selected day around the number.
const MARK_DIAMETER: f32 = 36.0;
/// Width of today's ring.
const RING_WIDTH: f32 = 2.0;

/// Draws the picker for the month starting at `shown` (the first of a month; the arrows move it) with `selected`
/// filled and `today` ringed; returns the day the user picked this frame, if any.
pub(crate) fn show(ui: &mut Ui, shown: &mut Date, selected: Date, today: Date) -> Option<Date> {
    ui.set_width(WIDTH);
    header(ui, shown);
    weekdays(ui);
    days(ui, *shown, selected, today)
}

/// The picker in a popup below `button`, which toggles it. Opening starts at `selected`'s month, wherever the arrows
/// left it last time. Escape, a click outside, and picking a day close it. Returns the day picked this frame.
pub(crate) fn popup(ui: &Ui, button: &Response, selected: Date, today: Date) -> Option<Date> {
    let state = button.id.with("month picker");
    if button.clicked() {
        ui.data_mut(|data| data.insert_temp(state, selected.first_of_month()));
    }
    let mut picked = None;
    Popup::from_toggle_button_response(button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut shown = ui
                .data(|data| data.get_temp::<Date>(state))
                .unwrap_or_else(|| selected.first_of_month());
            picked = show(ui, &mut shown, selected, today);
            ui.data_mut(|data| data.insert_temp(state, shown));
            if picked.is_some() {
                ui.close();
            }
        });
    picked
}

/// "‹ Dezember 2026 ›": the arrows move `shown` a month.
fn header(ui: &mut Ui, shown: &mut Date) {
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, MIN_TOUCH), Sense::hover());
    let square = vec2(MIN_TOUCH, MIN_TOUCH);
    let previous = arrow(
        ui,
        Rect::from_min_size(row.min, square),
        CARET_LEFT,
        &t!("calendar.previous_month"),
    );
    let next = arrow(
        ui,
        Rect::from_min_size(pos2(row.right() - MIN_TOUCH, row.top()), square),
        CARET_RIGHT,
        &t!("calendar.next_month"),
    );
    let label = t!(
        "calendar.month_label",
        month = format::month_long(shown.month()),
        year = shown.year()
    );
    let middle = Rect::from_min_max(
        pos2(row.left() + MIN_TOUCH, row.top()),
        pos2(row.right() - MIN_TOUCH, row.bottom()),
    );
    ui.put(middle, Label::new(RichText::new(label).strong()));
    for (clicked, months) in [(previous, -1), (next, 1)] {
        if clicked && let Ok(moved) = shown.checked_add(months.months()) {
            *shown = moved;
        }
    }
}

/// An icon button in `rect` named `name` for screen readers; returns whether it was clicked.
fn arrow(ui: &mut Ui, rect: Rect, icon: &str, name: &str) -> bool {
    let response = ui.put(rect, Button::new(icon));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    response.clicked()
}

/// The weekday names, Monday first.
fn weekdays(ui: &mut Ui) {
    let (row, _) = ui.allocate_exact_size(
        vec2(WIDTH, ui.text_style_height(&TextStyle::Small) + GAP),
        Sense::hover(),
    );
    for (index, weekday) in WEEKDAYS.into_iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(
                row.left() + (MIN_TOUCH + GAP) * f32::from(u8::try_from(index).unwrap_or(0)),
                row.top(),
            ),
            vec2(MIN_TOUCH, row.height()),
        );
        ui.put(
            cell,
            Label::new(RichText::new(format::weekday_short(weekday)).small().weak()),
        );
    }
}

/// The six weeks of the month `shown` starts; returns the day clicked.
fn days(ui: &mut Ui, shown: Date, selected: Date, today: Date) -> Option<Date> {
    let (grid, _) = ui.allocate_exact_size(vec2(WIDTH, (MIN_TOUCH + GAP) * f32::from(ROWS) - GAP), Sense::hover());
    let mut picked = None;
    for (index, date) in CalendarView::new(CalendarMode::Month, shown)
        .days()
        .into_iter()
        .enumerate()
    {
        let (row, column) = (index / usize::from(COLUMNS), index % usize::from(COLUMNS));
        let rect = Rect::from_min_size(
            pos2(
                grid.left() + (MIN_TOUCH + GAP) * f32::from(u8::try_from(column).unwrap_or(0)),
                grid.top() + (MIN_TOUCH + GAP) * f32::from(u8::try_from(row).unwrap_or(0)),
            ),
            vec2(MIN_TOUCH, MIN_TOUCH),
        );
        if day(ui, rect, date, (shown.year(), shown.month()), selected, today) {
            picked = Some(date);
        }
    }
    picked
}

/// One day as a button of its own named with the long day label; returns whether it was clicked. Days of other
/// months are weak, today has a ring, the selected day is filled.
fn day(ui: &mut Ui, rect: Rect, date: Date, month: (i16, i8), selected: Date, today: Date) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("month picker day", date)), Sense::click());
    let name = format::day_label(date);
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), date == selected, &name));
    if !ui.is_rect_visible(rect) {
        return response.clicked();
    }
    let visuals = ui.visuals();
    let painter = ui.painter();
    let center = rect.center();
    let radius = MARK_DIAMETER / 2.0;
    let mark = visuals.selection.stroke.color;
    let color = if date == selected {
        painter.circle_filled(center, radius, visuals.selection.bg_fill);
        mark
    } else if (date.year(), date.month()) != month {
        visuals.weak_text_color()
    } else {
        visuals.text_color()
    };
    if response.hovered() && date != selected {
        painter.circle_filled(center, radius, ui.style().interact(&response).weak_bg_fill);
    }
    if date == today {
        painter.circle_stroke(center, radius, Stroke::new(RING_WIDTH, mark));
    }
    if response.has_focus() {
        painter.rect_stroke(rect, 4.0, visuals.widgets.hovered.bg_stroke, egui::StrokeKind::Inside);
    }
    painter.text(
        center,
        Align2::CENTER_CENTER,
        date.day().to_string(),
        TextStyle::Body.resolve(ui.style()),
        color,
    );
    response.clicked()
}

#[cfg(test)]
mod tests;
