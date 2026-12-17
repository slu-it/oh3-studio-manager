//! The bookings page's status filter: a button like the status dropdown that opens a list with a checkbox per status. The
//! list stays open while statuses are ticked; a click beside it or Escape closes it.

use egui::accesskit::Role;
use egui::{Checkbox, ComboBox, Id, IdSalt, PopupCloseBehavior, RichText, Ui, UiBuilder, WidgetInfo};
use oh3_core::BookingStatus;
use rust_i18n::t;

use crate::booking_status::{self, StatusSet};
use crate::style::keep_focus_in_view;
use crate::widgets::status_dropdown::LIST_HEIGHT;

/// The filter with the id `id`, `width` wide, over `selected`. The button shows "all statuses", the one status with its
/// icon and name, the icons of several, or "no status". Returns whether a status was ticked or unticked this frame.
pub(crate) fn show(ui: &mut Ui, id: Id, width: f32, selected: &mut StatusSet) -> bool {
    // The id `ComboBox` gives its button.
    let button = ui.make_persistent_id(IdSalt::new(id));
    let was_open = ComboBox::is_open(ui.ctx(), button);
    let shown = names(*selected);
    let statuses: Vec<BookingStatus> = selected.iter().collect();
    let combo = ComboBox::from_id_salt(id)
        .width(width)
        .height(LIST_HEIGHT)
        // A tick keeps the list open.
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    // The text alone says it: all statuses or none.
    let said = *selected == StatusSet::ALL || *selected == StatusSet::NONE;
    let combo = match statuses[..] {
        _ if said => combo.selected_text(shown.clone()),
        [status] => combo.selected_text((RichText::new(booking_status::glyph(status)), shown.clone())),
        _ => {
            let glyphs: Vec<&str> = statuses.iter().map(|status| booking_status::glyph(*status)).collect();
            combo.selected_text(RichText::new(glyphs.join(" ")))
        }
    };
    let mut changed = false;
    let response = combo
        .show_ui(ui, |ui| {
            for status in BookingStatus::ALL {
                let mut ticked = selected.contains(status);
                let name = booking_status::name(status);
                // The id comes from the status, never from its place.
                let scope = UiBuilder::new().scope_id(checkbox_scope(button, status));
                let content = (RichText::new(booking_status::glyph(status)), name.clone());
                let item = ui
                    .scope_builder(scope, |ui| ui.add(Checkbox::new(&mut ticked, content)))
                    .inner;
                // The icon is a text of the icon font: a screen reader gets the name alone.
                item.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, ticked, &name));
                if item.changed() {
                    selected.toggle(status);
                    changed = true;
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    // The icons are texts of the icon font: a screen reader gets the names alone.
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.label = Some(if said {
            shown.clone()
        } else {
            t!("booking.status_filter_name", names = shown).into_owned()
        });
        info.current_text_value = Some(shown.clone());
        info
    });
    if was_open && !ComboBox::is_open(ui.ctx(), button) {
        // egui ends the focus at Escape, and the checkbox that had it is gone: where the keyboard was on the button or in
        // the list, the focus goes back to the button. A text field that a click beside the list focused took the focus
        // at the press, a frame before the list closes at the release. A click on the button closes the list before it is
        // drawn: the checkboxes' ids come from their statuses.
        let had = ui.memory(|memory| {
            std::iter::once(button)
                .chain(BookingStatus::ALL.map(|status| checkbox_id(button, status)))
                .any(|id| memory.had_focus_last_frame(id))
        });
        if had {
            response.request_focus();
        }
    }
    if ComboBox::is_open(ui.ctx(), button) {
        close_when_the_focus_left(ui, button, was_open);
    }
    response.on_hover_text(shown);
    changed
}

/// Closes the open list of the filter whose button has the id `button` when the keyboard focus went to another widget
/// while it was open: Tab past the last checkbox takes it to the next widget, and the list does not stay open over that.
/// A focus that was elsewhere when the list opened (a screen reader opens it without moving the focus) and no focus (a
/// mouse user) leave it open.
fn close_when_the_focus_left(ui: &Ui, button: Id, was_open: bool) {
    let seen = button.with("focus while open");
    let focused = ui.memory(egui::Memory::focused);
    let before = if was_open {
        ui.data(|data| data.get_temp::<Option<Id>>(seen)).flatten()
    } else {
        focused
    };
    let ours = |id: Id| {
        id == button
            || BookingStatus::ALL
                .iter()
                .any(|status| checkbox_id(button, *status) == id)
    };
    if focused.is_some_and(|id| Some(id) != before && !ours(id)) {
        // `ComboBox` keeps its list open under this id.
        egui::Popup::close_id(ui.ctx(), button.with("popup"));
    } else {
        ui.data_mut(|data| data.insert_temp(seen, focused));
    }
}

/// The scope of the checkbox of `status` in the list of the filter whose button has the id `button`.
fn checkbox_scope(button: Id, status: BookingStatus) -> Id {
    button.with(("status filter", status))
}

/// The id of the checkbox of `status`, drawn or not: the checkbox is the first widget in [`checkbox_scope`], and egui 0.38
/// gives the first widget of a `Ui` with an explicit scope id that id's value plus one (`Ui::new_child`). The focus tests
/// fail if it ever does otherwise.
fn checkbox_id(button: Id, status: BookingStatus) -> Id {
    Id::unique(checkbox_scope(button, status).value().wrapping_add(1))
}

/// What the filter says it shows: "all statuses", "no status", or the names of the ticked statuses.
fn names(selected: StatusSet) -> String {
    if selected == StatusSet::ALL {
        t!("booking.all_statuses").into_owned()
    } else if selected == StatusSet::NONE {
        t!("booking.no_status").into_owned()
    } else {
        let names: Vec<String> = selected.iter().map(booking_status::name).collect();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests;
