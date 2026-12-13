//! The Configuration page, on one of its tabs (the tab control and the tabs' content come in a later package).

use oh3_core::ConfigTab;
use rust_i18n::t;

pub(crate) fn show(ui: &mut egui::Ui, tab: ConfigTab) {
    super::header(ui, &t!("nav.configuration"), |_| {});
    match tab {
        ConfigTab::Display => {}
    }
}
