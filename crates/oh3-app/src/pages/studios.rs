//! The Studios page: the list of all studios (filled by a later package).

use rust_i18n::t;

pub(crate) fn show(ui: &mut egui::Ui) {
    super::header(ui, &t!("nav.studios"), |_| {});
}
