//! The Overview page: the start page. Empty for now.

use rust_i18n::t;

pub(crate) fn show(ui: &mut egui::Ui) {
    super::header(ui, &t!("nav.overview"), None, |_| {});
}
