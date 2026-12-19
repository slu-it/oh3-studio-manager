//! The entry types tab of the Configuration page: the shared [`ordered_list`] with one row per entry type in the
//! confirmed order and an add row last. A pencil edits a type, a trash deletes it, dragging its grip moves it. A row's
//! name is no button: there is no page of a type to open.

use egui_phosphor::regular::{FLAG, USER};
use oh3_core::{EntryType, EntryTypeId, StaffingRole, TypePattern};
use rust_i18n::t;

use oh3_sheets::Dialogs;
use oh3_ui::type_patterns;
use oh3_ui::widgets::list_row::RowAction;
use oh3_ui::widgets::ordered_list::{self, Leading, Row};

/// What a screen reader hears after a type's name: its pattern unless plain, then its planning role when it is not
/// the default.
fn accessible_suffix(kind: &EntryType) -> Option<String> {
    let pattern = (kind.pattern != TypePattern::Plain).then(|| type_patterns::name(kind.pattern));
    let role = match kind.staffing {
        StaffingRole::Binds => Some(t!("type.needs_person_suffix").into_owned()),
        StaffingRole::NeedsFree => None,
        StaffingRole::Marker => Some(t!("type.marker_suffix").into_owned()),
    };
    let parts: Vec<String> = [pattern, role].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Draws the tab; returns the new order of all entry type ids when the user dropped a type in a new place.
pub(crate) fn show(ui: &mut egui::Ui, types: &[EntryType], dialogs: &mut Dialogs) -> Option<Vec<EntryTypeId>> {
    // Only a screen reader hears the pattern's name and the flag after the type's; the swatch and the icon show them.
    let suffixes: Vec<Option<String>> = types.iter().map(accessible_suffix).collect();
    let rows: Vec<Row<'_, EntryTypeId>> = types
        .iter()
        .zip(&suffixes)
        .map(|(kind, suffix)| {
            let name = kind.name.as_str();
            Row {
                id: kind.id,
                label: name,
                leading: Leading::Pattern(kind.pattern),
                accessible_suffix: suffix.as_deref(),
                trailing_icon: match kind.staffing {
                    StaffingRole::Binds => Some(USER),
                    StaffingRole::NeedsFree => None,
                    StaffingRole::Marker => Some(FLAG),
                },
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
