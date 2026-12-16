//! The Bookings page: the bookings in a sortable table, by period, status and search.

use rust_i18n::t;

/// Draws the page.
pub(crate) fn show(ui: &mut egui::Ui) {
    super::header(ui, &t!("nav.bookings"), None, |_| {});
}
