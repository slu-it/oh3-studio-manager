//! The entry types tab of the Configuration page: the shared [`ordered_list`] with one row per entry type in the
//! confirmed order and an add row last. A pencil edits a type, a trash deletes it, dragging its grip moves it. A row's
//! name is no button: there is no page of a type to open.

use oh3_core::{EntryType, EntryTypeId, TypePattern};
use rust_i18n::t;

use crate::dialogs::Dialogs;
use crate::type_patterns;
use crate::widgets::list_row::RowAction;
use crate::widgets::ordered_list::{self, Leading, Row};

/// Draws the tab; returns the new order of all entry type ids when the user dropped a type in a new place.
pub(crate) fn show(ui: &mut egui::Ui, types: &[EntryType], dialogs: &mut Dialogs) -> Option<Vec<EntryTypeId>> {
    let pattern_names: Vec<String> = types.iter().map(|kind| type_patterns::name(kind.pattern)).collect();
    let rows: Vec<Row<'_, EntryTypeId>> = types
        .iter()
        .zip(&pattern_names)
        .map(|(kind, pattern_name)| {
            let name = kind.name.as_str();
            Row {
                id: kind.id,
                label: name,
                leading: Leading::Pattern(kind.pattern),
                // Only a screen reader hears the pattern's name after the type's; the swatch shows it.
                accessible_suffix: (kind.pattern != TypePattern::Plain).then_some(pattern_name.as_str()),
                opens: false,
                edit_label: t!("type.edit_label", name = name).into_owned(),
                delete_label: t!("type.delete_label", name = name).into_owned(),
                move_label: t!("type.move_label", name = name).into_owned(),
            }
        })
        .collect();
    let outcome = ordered_list::show(ui, &rows, &t!("type.add"), &t!("type.empty"), |_| {});
    if let Some((id, action)) = outcome.action
        && let Some(kind) = types.iter().find(|kind| kind.id == id)
    {
        match action {
            RowAction::Edit => dialogs.open_edit_type(kind),
            RowAction::Delete => dialogs.ask_delete_type(kind),
            // The names of this tab's rows are no buttons.
            RowAction::Open => {}
        }
    }
    if outcome.add {
        dialogs.open_new_type();
    }
    outcome.reordered
}

#[cfg(test)]
mod tests;
