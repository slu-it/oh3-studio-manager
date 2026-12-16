//! A booking's page: its data, its entries, and the day view of all studios around them.

use oh3_core::{Booking, BookingId, Page};
use rust_i18n::t;

use super::PageContext;
use crate::app::directory::Directory;
use crate::widgets::customer_picker::name_of;

/// Draws the page of the booking `id`; nothing if it is not in the app's list. That cannot happen, because the app calls
/// [`oh3_core::Navigation::bookings_changed`] with every new list and opens no other.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut PageContext<'_>, id: BookingId) {
    let Some(summary) = cx.directory.booking(id) else {
        return;
    };
    if super::back_button(ui, &t!("nav.bookings")) {
        cx.navigation.go(Page::Bookings);
    }
    super::header(ui, &title(&summary.booking, cx.directory), None, |_| {});
}

/// What the page is called: the booking's title, else the name of its customer.
fn title(booking: &Booking, directory: &Directory) -> String {
    let title = booking.details.title();
    if title.is_empty() {
        name_of(directory, Some(booking.customer))
    } else {
        title.to_owned()
    }
}

#[cfg(test)]
mod tests;
