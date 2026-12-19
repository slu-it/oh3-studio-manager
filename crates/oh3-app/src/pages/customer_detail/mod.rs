//! A customer's page: their contact data and notes, and below them their bookings and their entries. The whole
//! page scrolls where the window is too low for it.

mod entries;
mod facts;
mod state;
mod tables;

use egui::{ScrollArea, Sides, Ui};
use egui_phosphor::regular::{CARET_LEFT, PENCIL_SIMPLE, PLUS, TRASH};
use oh3_core::{Customer, CustomerId, Page};
use rust_i18n::t;

pub(crate) use state::CustomerPageState;

use super::{PageContext, action};
use oh3_ui::style::{MIN_TOUCH, button_width, destructive};

/// The room the title keeps at least, in points, before the actions go to the row of the way back.
const LEAST_TITLE: f32 = 200.0;

/// Draws the page of the customer `id`; nothing if they are not in the app's list or were deleted. That cannot happen,
/// because the app calls [`oh3_core::Navigation::customers_changed`] with every new list.
pub(crate) fn show(ui: &mut Ui, cx: &mut PageContext<'_>, id: CustomerId) {
    let directory = cx.directory;
    let Some(customer) = directory.customer(id).filter(|customer| !customer.archived) else {
        return;
    };
    cx.customer_page.enter(id);
    let visit = cx.customer_page.visit();
    // A solid scroll bar takes its own room right of the page; what is inside keeps the bar it has on the other pages.
    let room = ui.available_height();
    let floating = std::mem::replace(&mut ui.spacing_mut().scroll, egui::style::ScrollStyle::solid());
    // Scroll positions are kept by the ids: with the visit in them, each visit starts at the top.
    let area = ScrollArea::vertical()
        .id_salt(("customer page", id, visit))
        .auto_shrink(false);
    area.show(ui, |ui| {
        ui.spacing_mut().scroll = floating;
        let top = ui.cursor().top();
        header(ui, cx, customer);
        facts::show(ui, customer, visit);
        // The table fills the rest of the window, but is never lower than a few rows. Measured in the page, not on the
        // screen: there it depends on how far the page is scrolled.
        let left = room - (ui.cursor().top() - top) - ui.spacing().item_spacing.y;
        let height = left.max(tables::least_height(ui));
        let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), height));
        tables::show(ui, cx, customer, rect);
    });
}

/// What the header's buttons ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    NewBooking,
    Edit,
    Delete,
}

/// The way back to the table; then the name, and New booking, Edit and Delete. In a window too narrow for all of them the
/// buttons are in the row of the way back, or, where that is too narrow for them as well, in a row of their own under the
/// name.
fn header(ui: &mut Ui, cx: &mut PageContext<'_>, customer: &Customer) {
    let mut asked = None;
    let new = t!("booking.new");
    let (edit, delete) = (t!("action.edit"), t!("action.delete"));
    // In the order they are seen, from the left; a row that sits at the right draws them from the right.
    let mut draw = |ui: &mut Ui, from_the_left: bool| {
        let red = destructive(ui.visuals());
        let mut all = [
            (Asked::NewBooking, PLUS, &new, None),
            (Asked::Edit, PENCIL_SIMPLE, &edit, None),
            (Asked::Delete, TRASH, &delete, Some(red)),
        ];
        if !from_the_left {
            all.reverse();
        }
        for (what, icon, text, color) in all {
            if action(ui, icon, text, color).clicked() {
                asked = Some(what);
            }
        }
    };
    let back = |ui: &mut Ui| super::back_button(ui, &t!("nav.customers"));
    let texts = [(PLUS, &new), (PENCIL_SIMPLE, &edit), (TRASH, &delete)];
    let buttons: f32 = texts
        .iter()
        .map(|(icon, text)| button_width(ui, &format!("{icon} {text}")) + ui.spacing().item_spacing.x)
        .sum();
    let back_width = button_width(ui, &format!("{CARET_LEFT} {}", t!("nav.customers"))).max(MIN_TOUCH);
    let room = ui.available_width();
    let leave = if room >= LEAST_TITLE + buttons {
        let leave = back(ui);
        super::header(ui, customer.details.name(), None, |ui| draw(ui, false));
        leave
    } else if room >= back_width + buttons {
        let (leave, ()) = Sides::new().show(ui, back, |ui| draw(ui, false));
        super::header(ui, customer.details.name(), None, |_| {});
        leave
    } else {
        // Not even the way back and the buttons fit side by side: the buttons have a row of their own under the name.
        let leave = back(ui);
        super::header(ui, customer.details.name(), None, |_| {});
        ui.horizontal(|ui| draw(ui, true));
        leave
    };
    if leave {
        cx.navigation.go(Page::Customers);
    }
    match asked {
        Some(Asked::NewBooking) => cx.dialogs.open_new_booking_for(oh3_core::local(cx.now).0, customer.id),
        Some(Asked::Edit) => cx.dialogs.open_edit_customer(customer),
        Some(Asked::Delete) => cx.dialogs.ask_delete_customer(customer),
        None => {}
    }
}

#[cfg(test)]
mod tests;
