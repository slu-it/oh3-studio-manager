//! The Customers page: a search field over a sortable table of the customers.

use egui::Id;
use oh3_core::Customer;
use rust_i18n::t;

use crate::app::directory::Directory;
use crate::dialogs::Dialogs;
use crate::widgets::list_row::{RowAction, hashed};
use crate::widgets::search_field;
use crate::widgets::table::{self, Cell, Direction, RowLabels, Sort, Table, Width};

mod rows;

use self::rows::{Column, RowCache, column_text};

/// What the page keeps while another page is shown: the search text, the order and the rows worked out for them. The
/// table keeps its scroll position by its own id.
#[derive(Debug)]
pub(crate) struct CustomersState {
    query: String,
    sort: Sort<Column>,
    cache: RowCache,
}

impl Default for CustomersState {
    fn default() -> Self {
        Self {
            query: String::new(),
            sort: Sort {
                column: Column::Name,
                direction: Direction::Ascending,
            },
            cache: RowCache::default(),
        }
    }
}

impl CustomersState {
    /// How many times the rows were worked out.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> u32 {
        self.cache.computed()
    }
}

/// The search field's id, which Cmd/Ctrl+F focuses.
fn search_id() -> Id {
    Id::unique("customers_search")
}

/// The columns, in the order they show.
fn columns() -> [table::Column<Column>; 3] {
    let column = |key, title: String, width, rank| table::Column {
        key,
        title,
        width,
        rank,
        sortable: true,
    };
    [
        column(
            Column::Name,
            t!("customer.name").into_owned(),
            Width::Share {
                weight: 2.0,
                min: 160.0,
            },
            0,
        ),
        column(
            Column::Email,
            t!("customer.email").into_owned(),
            Width::Share {
                weight: 2.0,
                min: 180.0,
            },
            1,
        ),
        column(Column::Phone, t!("customer.phone").into_owned(), Width::Fixed(160.0), 2),
    ]
}

/// Draws the page.
pub(crate) fn show(ui: &mut egui::Ui, state: &mut CustomersState, directory: &Directory, dialogs: &mut Dialogs) {
    super::header(ui, &t!("nav.customers"), None, |_| {});
    let CustomersState { query, sort, cache } = state;
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        ui.memory_mut(|memory| memory.request_focus(search_id()));
    }
    search_field::show(
        ui,
        search_id(),
        &t!("customer.search_hint"),
        &t!("customer.search_clear"),
        query,
    );
    ui.add_space(ui.spacing().item_spacing.y);
    let customers = directory.customers();
    let rows = cache.rows(directory.customers_generation(), customers, query, *sort);
    let customer = |row: usize| -> &Customer { &customers[rows[row]] };
    let empty = if query.trim().is_empty() {
        t!("customer.empty")
    } else {
        t!("customer.no_match")
    };
    let columns = columns();
    let outcome = table::show(
        ui,
        &Table {
            id: "customers",
            columns: &columns,
            sort: *sort,
            listing: hashed(query),
            rows: rows.len(),
            empty: &empty,
            row_actions: true,
        },
        |row| customer(row).id,
        |row, column| Cell {
            text: column_text(&customer(row).details, column).to_owned(),
            ..Cell::default()
        },
        |row| {
            let name = customer(row).details.name();
            RowLabels {
                edit: t!("customer.edit_label", name = name).into_owned(),
                delete: t!("customer.delete_label", name = name).into_owned(),
            }
        },
    );
    if let Some(next) = outcome.sort {
        *sort = next;
    }
    if let Some((row, RowAction::Delete)) = outcome.action {
        dialogs.ask_delete_customer(customer(row));
    }
}

#[cfg(test)]
mod tests;
