//! A button like a dropdown that opens a list with a checkbox per item. The list stays open while items are ticked; a
//! click beside it or Escape closes it.

use std::fmt::Debug;
use std::hash::Hash;

use egui::accesskit::Role;
use egui::{Atoms, Checkbox, ComboBox, Id, IdSalt, Key, PopupCloseBehavior, Response, Ui, UiBuilder, WidgetInfo};

use crate::style::keep_focus_in_view;
use crate::widgets::keys::drop_presses;

/// What the button shows and says.
#[derive(Debug)]
pub struct Shown {
    /// What is painted on the button: a text, or icons and text.
    pub content: Atoms<'static>,
    /// The accessible name.
    pub name: String,
    /// The accessible value.
    pub value: String,
}

/// One checkbox of the list.
#[derive(Debug)]
pub struct Item<K> {
    /// What tells the item apart: the checkbox's id comes from it, never from the item's place.
    pub key: K,
    /// What the checkbox shows.
    pub content: Atoms<'static>,
    /// The checkbox's accessible name.
    pub name: String,
    pub ticked: bool,
}

/// The list with the id `id`, `width` wide, at most `height` tall, over `items`. Returns the button's response and the
/// item ticked (`true`) or unticked this frame, if any; of two items changed in one frame only the last is reported.
pub fn show<K: Copy + Hash + Debug>(
    ui: &mut Ui,
    id: Id,
    (width, height): (f32, f32),
    shown: Shown,
    items: Vec<Item<K>>,
) -> (Response, Option<(K, bool)>) {
    // The id `ComboBox` gives its button.
    let button = ui.make_persistent_id(IdSalt::new(id));
    let was_open = ComboBox::is_open(ui.ctx(), button);
    let ids: Vec<Id> = std::iter::once(button)
        .chain(items.iter().map(|item| checkbox_id(button, item.key)))
        .collect();
    ignore_repeats(ui, &ids);
    let mut changed = None;
    let response = ComboBox::from_id_salt(id)
        .width(width)
        .height(height)
        // A tick keeps the list open.
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(shown.content)
        .show_ui(ui, |ui| {
            for Item {
                key,
                content,
                name,
                mut ticked,
            } in items
            {
                let scope = UiBuilder::new().scope_id(checkbox_scope(button, key));
                let item = ui
                    .scope_builder(scope, |ui| ui.add(Checkbox::new(&mut ticked, content)))
                    .inner;
                // An icon is a text of the icon font: a screen reader gets the name alone.
                item.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, ticked, &name));
                if item.changed() {
                    changed = Some((key, ticked));
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.enabled = ui.is_enabled();
        info.label = Some(shown.name.clone());
        info.current_text_value = Some(shown.value.clone());
        info
    });
    if was_open && !ComboBox::is_open(ui.ctx(), button) {
        // egui ends the focus at Escape, and the checkbox that had it is gone: where the keyboard was on the button or in
        // the list, the focus goes back to the button. A text field that a click beside the list focused took the focus
        // at the press, a frame before the list closes at the release. A click on the button closes the list before it is
        // drawn: the checkboxes' ids come from their items.
        let had = ui.memory(|memory| ids.iter().any(|id| memory.had_focus_last_frame(*id)));
        if had {
            response.request_focus();
        }
    }
    if ComboBox::is_open(ui.ctx(), button) {
        close_when_the_focus_left(ui, button, &ids, was_open);
    }
    (response, changed)
}

/// Takes the repeats of a held Enter or Space out of this frame's input while the button or a checkbox has the focus: only
/// a first press counts. egui lets a repeat click the focused widget, which would tick a checkbox again, or open and close
/// the list again.
fn ignore_repeats(ui: &Ui, ours: &[Id]) {
    if ui.memory(|memory| memory.focused().is_some_and(|id| ours.contains(&id))) {
        ui.input_mut(|input| drop_presses(input, &[Key::Enter, Key::Space], true));
    }
}

/// Closes the open list whose button has the id `button` when the keyboard focus went to another widget than those of
/// `ours` while it was open: Tab past the last checkbox takes it to the next widget, and the list does not stay open over
/// that. A focus that was elsewhere when the list opened (a screen reader opens it without moving the focus) and no focus
/// (a mouse user) leave it open.
fn close_when_the_focus_left(ui: &Ui, button: Id, ours: &[Id], was_open: bool) {
    let seen = button.with("focus while open");
    let focused = ui.memory(egui::Memory::focused);
    let before = if was_open {
        ui.data(|data| data.get_temp::<Option<Id>>(seen)).flatten()
    } else {
        focused
    };
    if focused.is_some_and(|id| Some(id) != before && !ours.contains(&id)) {
        // `ComboBox` keeps its list open under this id.
        egui::Popup::close_id(ui.ctx(), button.with("popup"));
    } else {
        ui.data_mut(|data| data.insert_temp(seen, focused));
    }
}

/// The scope of the checkbox of the item `key` in the list whose button has the id `button`.
fn checkbox_scope<K: Hash + Debug>(button: Id, key: K) -> Id {
    button.with(key)
}

/// The id of the checkbox of the item `key`, drawn or not: the checkbox is the first widget in [`checkbox_scope`], and
/// egui 0.38 gives the first widget of a `Ui` with an explicit scope id that id's value plus one (`Ui::new_child`). The
/// focus tests fail if it ever does otherwise.
fn checkbox_id<K: Hash + Debug>(button: Id, key: K) -> Id {
    Id::unique(checkbox_scope(button, key).value().wrapping_add(1))
}

#[cfg(test)]
mod tests;
