//! The bookings page's payment filter: a dropdown like the status dropdown with the items "any payment", "paid" (with
//! the euro icon of the table's Paid column) and "unpaid". A pick closes the list.

use egui::accesskit::Role;
use egui::{Button, ComboBox, Id, IdSalt, Key, RichText, Ui, UiBuilder, WidgetInfo};
use egui_phosphor::regular::CURRENCY_EUR;
use rust_i18n::t;

use crate::booking_status::Payment;
use crate::style::keep_focus_in_view;
use crate::widgets::keys::drop_presses;

/// The items, in the order of the list.
const ITEMS: [Payment; 3] = [Payment::All, Payment::Paid, Payment::Unpaid];

/// The filter with the id `id`, `width` wide, over `payment`. Returns whether the user picked another item this frame.
pub(crate) fn show(ui: &mut Ui, id: Id, width: f32, payment: &mut Payment) -> bool {
    let shown = name(*payment);
    // The id `ComboBox` gives its button.
    let button = ui.make_persistent_id(IdSalt::new(id));
    let was_open = ComboBox::is_open(ui.ctx(), button);
    ignore_repeats(ui, button);
    let mut picked = None;
    let combo = ComboBox::from_id_salt(id).width(width);
    let combo = match glyph(*payment) {
        Some(glyph) => combo.selected_text((RichText::new(glyph), shown.clone())),
        None => combo.selected_text(shown.clone()),
    };
    let response = combo
        .show_ui(ui, |ui| {
            for item in ITEMS {
                let chosen = item == *payment;
                let item_name = name(item);
                // The id comes from the item, never from its place.
                let scope = UiBuilder::new().scope_id(item_scope(button, item));
                let item_button = match glyph(item) {
                    Some(glyph) => Button::selectable(chosen, (RichText::new(glyph), item_name.clone())),
                    None => Button::selectable(chosen, item_name.clone()),
                };
                let clicked = ui
                    .scope_builder(scope, |ui| {
                        let response = ui.add(item_button);
                        // The icon is a text of the icon font: a screen reader gets the name alone.
                        response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &item_name));
                        response.clicked()
                    })
                    .inner;
                if clicked {
                    picked = Some(item);
                    // egui closes the list at a click of the pointer; Enter on the focused item needs this.
                    ui.close();
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    if was_open && !ComboBox::is_open(ui.ctx(), button) {
        // A pick, or Escape, closes the list and the item that had the focus is gone with it: where the keyboard was on
        // the button or in the list, the focus goes back to the button.
        // The list is not drawn in the frame that closes it: the ids come from the items.
        let had = ui.memory(|memory| {
            std::iter::once(button)
                .chain(ITEMS.map(|item| item_id(button, item)))
                .any(|id| memory.had_focus_last_frame(id))
        });
        if had {
            response.request_focus();
        }
    }
    // The icon is a text of the icon font: a screen reader gets the names alone.
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.label = Some(t!("booking.payment_filter_name", name = shown).into_owned());
        info.current_text_value = Some(shown.clone());
        info
    });
    response.on_hover_text(shown.clone());
    match picked {
        Some(item) if item != *payment => {
            *payment = item;
            true
        }
        _ => false,
    }
}

/// Takes the repeats of a held Enter or Space out of this frame's input while the button or an item has the focus: only a
/// first press counts. egui lets a repeat click the focused button, and the Enter that picked an item is still down when
/// the focus is back on the button, so each repeat would open and close the list again.
fn ignore_repeats(ui: &Ui, button: Id) {
    let ours = ui.memory(|memory| {
        memory
            .focused()
            .is_some_and(|id| id == button || ITEMS.iter().any(|item| item_id(button, *item) == id))
    });
    if ours {
        ui.input_mut(|input| drop_presses(input, &[Key::Enter, Key::Space], true));
    }
}

/// The scope of the item `item` in the list of the filter whose button has the id `button`.
fn item_scope(button: Id, item: Payment) -> Id {
    button.with(("payment filter", item))
}

/// The id of the button of `item`, drawn or not: it is the first widget in [`item_scope`], and egui 0.38 gives the first
/// widget of a `Ui` with an explicit scope id that id's value plus one (`Ui::new_child`), as `status_filter` relies on
/// for its checkboxes. The focus tests fail if it ever does otherwise.
fn item_id(button: Id, item: Payment) -> Id {
    Id::unique(item_scope(button, item).value().wrapping_add(1))
}

/// The name of `payment` in the current language: what the button and the list say.
fn name(payment: Payment) -> String {
    match payment {
        Payment::All => t!("booking.payment.all"),
        Payment::Paid => t!("booking.paid"),
        Payment::Unpaid => t!("booking.payment.unpaid"),
    }
    .into_owned()
}

/// The icon before the name of `payment`: the euro for paid.
fn glyph(payment: Payment) -> Option<&'static str> {
    (payment == Payment::Paid).then_some(CURRENCY_EUR)
}

#[cfg(test)]
mod tests;
