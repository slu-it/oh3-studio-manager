//! The customer picker: a button showing the customer chosen, which opens a searchable list of the customers to choose
//! another one or add a new one. It reports what the user chose and changes nothing itself.

mod list;

use egui::accesskit::Role;
use egui::{
    Button, Frame, Id, Key, Modifiers, Popup, PopupCloseBehavior, Response, Sense, Ui, UiBuilder, WidgetInfo, vec2,
};
use egui_phosphor::regular::CARET_DOWN;
use oh3_core::{Customer, CustomerId};
use rust_i18n::t;

use self::list::{List, Row, Rows, moved};
use super::list_row::add_row;
use super::search_field;
use crate::app::directory::Directory;
use crate::customer_rows::{BY_NAME, RowCache};
use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// Space between the search field, the list and the row below it that adds a customer.
const GAP: f32 = 4.0;

/// What the user chose in the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    /// This customer, or none.
    Picked(Option<CustomerId>),
    /// A customer still to be added, with the text searched for (trimmed, it may be empty) as the name.
    New(String),
}

/// The state of one picker, kept by the sheet that shows it.
#[derive(Debug, Default)]
pub(crate) struct CustomerPicker {
    /// What is typed into the open list's search field.
    query: String,
    /// The customers found with it.
    found: RowCache,
    /// The row the arrow keys moved to, which Enter picks.
    highlighted: Option<Row>,
    /// The customer added last from here, and the name given: the list of customers may come later or not at all.
    added: Option<(CustomerId, String)>,
}

/// The keys pressed for the list in one frame.
#[derive(Debug, Clone, Copy, Default)]
struct Keys {
    down: usize,
    up: usize,
    enter: bool,
}

impl Keys {
    /// The keys in `input`, which nothing else gets any more.
    fn take(input: &mut egui::InputState) -> Self {
        let mut count = |key| input.count_and_consume_key(Modifiers::NONE, key);
        Self {
            down: count(Key::ArrowDown),
            up: count(Key::ArrowUp),
            enter: count(Key::Enter) > 0,
        }
    }
}

/// The ids of what can have the keyboard focus in the open list.
#[derive(Debug, Clone, Copy)]
struct Ids {
    search: Id,
    list: Id,
    add: Id,
}

impl Ids {
    fn of(picker: Id) -> Self {
        Self {
            search: picker.with("search"),
            list: picker.with("list"),
            add: picker.with("add"),
        }
    }

    /// Whether the keyboard focus, on `focused`, is in the open list or nowhere.
    fn keep(&self, focused: Option<Id>) -> bool {
        let stops = [self.search, search_field::clear_id(self.search), self.list, self.add];
        focused.is_none_or(|id| stops.contains(&id))
    }
}

impl CustomerPicker {
    /// The customer `id` was just added as `name`: the button shows this name until the list of customers has them.
    pub(crate) fn added(&mut self, id: CustomerId, name: String) {
        self.added = Some((id, name));
    }

    /// Draws the picker with the id `id`: a button as wide as the row, showing the customer `selected`. Without one it
    /// says that there is none, or, if a customer is `required`, that one is to be chosen. Returns what the user chose.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        id: Id,
        selected: Option<CustomerId>,
        required: bool,
        directory: &Directory,
    ) -> Option<Choice> {
        let ids = Ids::of(id);
        let button = button(ui, id, &self.text(selected, required, directory));
        if button.clicked() {
            self.query.clear();
            self.highlighted = None;
        }
        let popup = Popup::default_response_id(&button);
        let was_open = Popup::is_id_open(ui.ctx(), popup);
        let width = button.rect.width() - Frame::popup(ui.style()).total_margin().sum().x;
        let mut choice = None;
        Popup::from_toggle_button_response(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(width);
                choice = self.contents(ui, ids, required, directory, !was_open);
                let focused = ui.memory(egui::Memory::focused);
                // Chosen, or Tab went on to another control, which the list may cover.
                if choice.is_some() || was_open && !ids.keep(focused) {
                    ui.close();
                } else if !was_open || focused.is_none() {
                    // A click beside the rows takes the focus away, and the list would get no keys any more.
                    ui.memory_mut(|memory| memory.request_focus(ids.search));
                }
            });
        let closed = was_open && !Popup::is_id_open(ui.ctx(), popup);
        if closed && ids.keep(ui.memory(egui::Memory::focused)) {
            button.request_focus();
        }
        choice
    }

    /// What the button shows for the customer `selected`.
    fn text(&self, selected: Option<CustomerId>, required: bool, directory: &Directory) -> String {
        let Some(id) = selected else {
            return if required {
                t!("customer.choose")
            } else {
                t!("customer.none")
            }
            .into_owned();
        };
        let added = || self.added.as_ref().filter(|(added, _)| *added == id);
        directory
            .customer(id)
            .map(shown_name)
            .or_else(|| added().map(|(_, name)| name.clone()))
            .unwrap_or_else(|| t!("customer.unknown").into_owned())
    }

    /// The open list: the search field, the customers found and the row that adds one. `opening`: this is its first
    /// frame. Returns what the user chose.
    fn contents(
        &mut self,
        ui: &mut Ui,
        ids: Ids,
        required: bool,
        directory: &Directory,
        opening: bool,
    ) -> Option<Choice> {
        ui.spacing_mut().item_spacing.y = GAP;
        let focused = ui.memory(egui::Memory::focused);
        // Taken before the search field sees them: Enter would end its focus. They count for what was typed until then.
        let keys = if [ids.search, ids.list].map(Some).contains(&focused) {
            ui.input_mut(Keys::take)
        } else {
            Keys::default()
        };
        let search = search_field::show(
            ui,
            ids.search,
            &t!("customer.search_hint"),
            &t!("customer.search_clear"),
            &mut self.query,
        );
        let customers = directory.customers();
        let generation = directory.customers_generation();
        let rows = Rows {
            nobody: !required,
            customers,
            found: self.found.rows(generation, customers, &self.query, BY_NAME),
        };
        let searching = !self.query.trim().is_empty();
        if search.changed() {
            self.highlighted = rows.first_found().filter(|_| searching);
        }
        let place = self.highlighted.and_then(|row| rows.place(row));
        let place = moved(place, (keys.down, keys.up), rows.len());
        self.highlighted = place.and_then(|place| rows.at(place));
        let all = customers.iter().filter(|customer| !customer.archived).count();
        let list = List {
            id: ids.list,
            rows,
            most: usize::from(!required) + all.max(1),
            anew: opening || search.changed(),
            highlighted: place,
            reveal: keys.down + keys.up > 0,
            nobody_found: if searching {
                t!("customer.no_match")
            } else {
                t!("customer.empty")
            },
        };
        let clicked = list.show(ui);
        let picked = clicked.or(self.highlighted.filter(|_| keys.enter));
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), MIN_TOUCH), Sense::hover());
        let query = self.query.trim();
        let label = if query.is_empty() {
            t!("customer.add")
        } else {
            t!("customer.add_named", query = query)
        };
        let add = add_row(ui, ids.add, row, &label);
        if add.clicked() {
            return Some(Choice::New(query.to_owned()));
        }
        picked.map(|row| match row {
            Row::Nobody => Choice::Picked(None),
            Row::Customer(id) => Choice::Picked(Some(id)),
        })
    }
}

/// The picker's button, showing `text`.
fn button(ui: &mut Ui, id: Id, text: &str) -> Response {
    // A scope with a fixed id: an error line appearing above would change the button's automatic id, and the focus comes
    // back to the button by its id.
    let button = ui
        .scope_builder(UiBuilder::new().scope_id(id), |ui| {
            let size = vec2(ui.available_width(), MIN_TOUCH);
            ui.add(Button::new(text).right_text(CARET_DOWN).truncate().min_size(size))
        })
        .inner;
    button.widget_info(|| WidgetInfo::labeled(Role::Button, button.enabled(), t!("customer.picker", name = text)));
    keep_focus_in_view(&button);
    button
}

/// The customer's name as a sheet shows it: marked if the customer was deleted.
pub(crate) fn shown_name(customer: &Customer) -> String {
    let name = customer.details.name();
    if customer.archived {
        t!("customer.deleted", name = name).into_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod tests;
