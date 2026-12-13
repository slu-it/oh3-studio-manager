//! A studio's detail page.

use oh3_core::Studio;

pub(crate) fn show(ui: &mut egui::Ui, studio: &Studio) {
    super::header(ui, studio.name.as_str(), |_| {});
}
