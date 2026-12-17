//! A dropdown of the booking statuses, each with its icon: the booking sheet and the booking's page set the status by it.

use egui::accesskit::Role;
use egui::{Button, ComboBox, Id, RichText, Ui, WidgetInfo};
use oh3_core::BookingStatus;

use crate::booking_status;
use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// Height of the open list: room for six items (each a touch target tall, with the gap between them), so that the five
/// statuses never scroll. The status filter's list of checkboxes has it too.
pub(crate) const LIST_HEIGHT: f32 = 6.0 * (MIN_TOUCH + 8.0);

/// Width of a dropdown that does not fill a sheet, and of the bookings page's status filter: the longest name,
/// "Nachbearbeitung", with its icon and the arrow (about 214 pt; `every_status_fits_in_a_dropdown_of_the_fixed_width`).
pub(crate) const WIDTH: f32 = 220.0;

/// The dropdown with the id `id`, `width` wide, over `selected`. `label` is the label of the field, which names the
/// control; without one the shown status does. Returns the status the user picked this frame.
pub(crate) fn show(
    ui: &mut Ui,
    (id, width): (Id, f32),
    label: Option<Id>,
    selected: BookingStatus,
) -> Option<BookingStatus> {
    let shown_name = booking_status::name(selected);
    let mut picked = None;
    let response = ComboBox::from_id_salt(id)
        .width(width)
        .height(LIST_HEIGHT)
        .selected_text((RichText::new(booking_status::glyph(selected)), shown_name.clone()))
        .show_ui(ui, |ui| {
            for status in BookingStatus::ALL {
                let chosen = status == selected;
                let name = booking_status::name(status);
                let content = (RichText::new(booking_status::glyph(status)), name.clone());
                let item = ui.add(Button::selectable(chosen, content));
                // The icon is a text of the icon font: a screen reader gets the name alone.
                item.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &name));
                if item.clicked() {
                    picked = Some(status);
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
