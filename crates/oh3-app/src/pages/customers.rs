//! The Customers page.

use rust_i18n::t;

/// Draws the page.
pub(crate) fn show(ui: &mut egui::Ui) {
    super::header(ui, &t!("nav.customers"), None, |_| {});
}
