//! The calendar's toolbar: Today, back and forward, the range label, the mode, the zoom and New booking.

use egui::accesskit::Role;
use egui::{Button, RichText, WidgetInfo, vec2};
use egui_phosphor::regular::{CARET_LEFT, CARET_RIGHT, MAGNIFYING_GLASS_MINUS, MAGNIFYING_GLASS_PLUS, PLUS};
use jiff::civil::Date;
use oh3_core::{CalendarMode, CalendarView};
use rust_i18n::t;

use super::format;
use crate::style::MIN_TOUCH;
use crate::widgets::{month_picker, segmented};

/// What a click in the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToolbarAction {
    Today,
    Previous,
    Next,
    Mode(CalendarMode),
    ZoomOut,
    ZoomIn,
    NewBooking,
    /// A day picked in the month picker the range label opens.
    GoTo(Date),
}

/// Space between the toolbar's controls and the text buttons' side padding: tighter than the page's, for the same
/// reason. Back and forward sit closer still, as a pair.
const SPACING: f32 = 6.0;
const BUTTON_PADDING: f32 = 8.0;
/// Space kept free left and right of a label in the mode control's segments.
const MODE_PADDING: f32 = 6.0;
pub(super) const ARROW_GAP: f32 = 2.0;

/// Draws the toolbar for `view` on `today` in one row (wrapping when narrow); New booking is enabled when `can_add`.
/// Returns what was clicked.
pub(super) fn show(ui: &mut egui::Ui, view: CalendarView, today: Date, can_add: bool) -> Option<ToolbarAction> {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = BUTTON_PADDING;
        toolbar(ui, view, today, can_add)
    })
    .inner
}

/// [`show`] with the toolbar's spacing applied.
fn toolbar(ui: &mut egui::Ui, view: CalendarView, today: Date, can_add: bool) -> Option<ToolbarAction> {
    let (action, new_booking) = egui::Sides::new().spacing(SPACING).shrink_left().show(
        ui,
        |ui| ui.horizontal_wrapped(|ui| navigation(ui, view, today)).inner,
        |ui| {
            let text = t!("calendar.new_booking");
            let response = ui.add_enabled(can_add, text_button(&format!("{PLUS} {text}")));
            // The accessible name is the text alone.
            response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), &text));
            response.clicked()
        },
    );
    if new_booking {
        Some(ToolbarAction::NewBooking)
    } else {
        action
    }
}

/// The toolbar's left part: Today, back, forward, the range label, the mode and the zoom.
fn navigation(ui: &mut egui::Ui, view: CalendarView, today: Date) -> Option<ToolbarAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.x = SPACING;
    if ui.add(text_button(&t!("calendar.today"))).clicked() {
        action = Some(ToolbarAction::Today);
    }
    if icon_button(ui, CARET_LEFT, &t!("calendar.previous")) {
        action = Some(ToolbarAction::Previous);
    }
    ui.add_space(ARROW_GAP - SPACING);
    if icon_button(ui, CARET_RIGHT, &t!("calendar.next")) {
        action = Some(ToolbarAction::Next);
    }
    // The label opens the month picker below it: whole, never broken over two rows.
    let range = ui.add(
        Button::new(RichText::new(format::range_label(view)).strong())
            .frame(false)
            .wrap_mode(egui::TextWrapMode::Extend)
            .min_size(vec2(0.0, MIN_TOUCH)),
    );
    if let Some(day) = month_picker::popup(ui, &range, view.anchor, today) {
        action = Some(ToolbarAction::GoTo(day));
    }
    let mut mode = view.mode;
    let options = [
        (CalendarMode::Day, t!("calendar.day").into_owned()),
        (CalendarMode::Week, t!("calendar.week").into_owned()),
        (CalendarMode::Month, t!("calendar.month_mode").into_owned()),
    ];
    let changed = segmented::show_fitted(ui, "calendar mode", &options, &mut mode, MODE_PADDING);
    if changed {
        action = Some(ToolbarAction::Mode(mode));
    }
    if icon_button(ui, MAGNIFYING_GLASS_MINUS, &t!("calendar.zoom_out")) {
        action = Some(ToolbarAction::ZoomOut);
    }
    if icon_button(ui, MAGNIFYING_GLASS_PLUS, &t!("calendar.zoom_in")) {
        action = Some(ToolbarAction::ZoomIn);
    }
    action
}

/// A button with `text`, at least a touch target in size.
fn text_button(text: &str) -> Button<'_> {
    Button::new(text).min_size(vec2(MIN_TOUCH, MIN_TOUCH))
}

/// A square icon button named `label` for screen readers; returns whether it was clicked.
fn icon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> bool {
    let response = ui.add(text_button(icon));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    response.clicked()
}
