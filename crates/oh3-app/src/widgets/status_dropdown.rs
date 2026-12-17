//! A dropdown of the booking statuses, each with its icon: the bookings page filters by it, the booking sheet sets it.

use egui::accesskit::Role;
use egui::{Button, ComboBox, Id, RichText, Ui, WidgetInfo};
use oh3_core::BookingStatus;

use crate::booking_status;
use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// Height of the open list: all six items without scrolling (each is a touch target tall, with the gap between them). The
/// status filter's list of five checkboxes has it too.
pub(crate) const LIST_HEIGHT: f32 = 6.0 * (MIN_TOUCH + 8.0);

/// Width of a dropdown that does not fill a sheet: "Abgeschlossen" with its icon and the arrow.
pub(crate) const WIDTH: f32 = 220.0;

/// What the user picked in the dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The first item, "all statuses": no filter.
    Any,
    Status(BookingStatus),
}

/// The dropdown with the id `id`, `width` wide, over `selected`. With `any` (the text of "no filter") it has that first
/// item, which picks [`Choice::Any`]; without, a status is always picked. `label` is the label of the field, which names the control; without
/// one the shown text does. Returns what the user picked this frame.
pub(crate) fn show(
    ui: &mut Ui,
    (id, width): (Id, f32),
    label: Option<Id>,
    selected: Option<BookingStatus>,
    any: Option<&str>,
) -> Option<Choice> {
    let combo = ComboBox::from_id_salt(id).width(width).height(LIST_HEIGHT);
    let shown_name = selected.map_or_else(|| any.unwrap_or_default().to_owned(), booking_status::name);
    let combo = match selected {
        Some(status) => combo.selected_text((RichText::new(booking_status::glyph(status)), shown_name.clone())),
        None => combo.selected_text(shown_name.clone()),
    };
    let mut picked = None;
    let response = combo
        .show_ui(ui, |ui| {
            if let Some(any) = any {
                let item = ui.add(Button::selectable(selected.is_none(), any));
                item.widget_info(|| WidgetInfo::selected(Role::Button, true, selected.is_none(), any));
                if item.clicked() {
                    picked = Some(Choice::Any);
                }
            }
            for status in BookingStatus::ALL {
                let chosen = Some(status) == selected;
                let name = booking_status::name(status);
                let content = (RichText::new(booking_status::glyph(status)), name.clone());
                let item = ui.add(Button::selectable(chosen, content));
                // The icon is a text of the icon font: a screen reader gets the name alone.
                item.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &name));
                if item.clicked() {
                    picked = Some(Choice::Status(status));
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    // The icon is a text of the icon font: the value a screen reader gets is the name alone, as the label of an
    // unlabelled dropdown is.
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.current_text_value = Some(shown_name.clone());
        if label.is_none() {
            info.label = Some(shown_name.clone());
        }
        info
    });
    if let Some(label) = label {
        response.labelled_by(label);
    }
    picked
}

#[cfg(test)]
mod tests;
