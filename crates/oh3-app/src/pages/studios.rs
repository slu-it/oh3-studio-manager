//! The Studios page: an inset-grouped list (ADR 0009) with one row per studio in the confirmed order and an add row
//! last (the shared [`ordered_list`]). A row opens the studio, a pencil edits it, a trash deletes it, dragging its grip
//! moves it. The whole page, header included, scrolls.

use oh3_core::{Navigation, Page, Studio, StudioId};
use rust_i18n::t;

use crate::dialogs::Dialogs;
use oh3_ui::studio_colors;
use oh3_ui::widgets::list_row::RowAction;
use oh3_ui::widgets::ordered_list::{self, Leading, Row};

/// Draws the page; returns the new order of all studio ids when the user dropped a studio in a new place.
pub(crate) fn show(
    ui: &mut egui::Ui,
    studios: &[Studio],
    navigation: &mut Navigation,
    dialogs: &mut Dialogs,
) -> Option<Vec<StudioId>> {
    let dark = ui.visuals().dark_mode;
    let rows: Vec<Row<'_, StudioId>> = studios
        .iter()
        .map(|studio| {
            let name = studio.name.as_str();
            Row {
                id: studio.id,
                label: name,
                leading: Leading::Dot(studio_colors::fill(studio.color, dark)),
                accessible_suffix: None,
                trailing_icon: None,
                opens: true,
                edit_label: t!("studio.edit_label", name = name).into_owned(),
                delete_label: t!("studio.delete_label", name = name).into_owned(),
                move_label: t!("studio.move_label", name = name).into_owned(),
            }
        })
        .collect();
    let outcome = ordered_list::show(ui, &rows, &t!("studio.add"), &t!("studio.empty"), |ui| {
        super::header(ui, &t!("nav.studios"), None, |_| {});
    });
    if let Some((id, action)) = outcome.action
        && let Some(studio) = studios.iter().find(|studio| studio.id == id)
    {
        match action {
            RowAction::Open => navigation.go(Page::Studio(id)),
            RowAction::Edit => dialogs.open_edit(studio),
            RowAction::Delete => dialogs.ask_delete(studio),
        }
    }
    if outcome.add {
        dialogs.open_new();
    }
    outcome.reordered
}

#[cfg(test)]
mod dot_tests;
#[cfg(test)]
mod drag_look_tests;
#[cfg(test)]
mod drag_support;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod tests;
