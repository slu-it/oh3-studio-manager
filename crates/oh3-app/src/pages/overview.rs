//! The Overview page: the start page, with the calendar of all studios.

use rust_i18n::t;

use super::PageContext;
use oh3_calendar::{self, Scope};

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut PageContext<'_>) {
    super::header(ui, &t!("nav.overview"), None, |_| {});
    let data = cx.calendar_data();
    cx.calendar_output = Some(oh3_calendar::show(
        ui,
        &mut cx.calendars.overview,
        Scope::Combined,
        &data,
        cx.now,
        !cx.dialogs.is_open(),
    ));
}
