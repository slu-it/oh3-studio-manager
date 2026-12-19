//! The Customers page: a search field over a sortable table of the customers.

use egui::Id;
use oh3_core::{Customer, Navigation, Page};
use rust_i18n::t;

use super::bookings::title_width;
use super::table_page;
use crate::dialogs::Dialogs;
use oh3_ui::customer_rows::{BY_NAME, Column, RowCache, column_text};
use oh3_ui::directory::Directory;
use oh3_ui::widgets::list_row::{RowAction, hashed};
use oh3_ui::widgets::search_field;
use oh3_ui::widgets::table::{self, Cell, RowLabels, Sort, Table, Width};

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
            sort: BY_NAME,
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

/// The columns, in the order they show. The number of bookings comes last and is dropped first: it is Fixed as wide as
/// its title (with room for the caret), which is wider than three digits; the table has no right-aligned column, so the
/// number stands under the start of its title.
fn columns(ctx: &egui::Context) -> [table::Column<Column>; 4] {
    let column = |key, title: String, width, rank| table::Column {
        key,
        title,
        width,
        rank,
        sortable: true,
        centered: false,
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
        {
            let title = t!("customer.bookings").into_owned();
            let width = Width::Fixed(title_width(ctx, &title));
            column(Column::Bookings, title, width, 3)
        },
    ]
}

/// Draws the page.
pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut CustomersState,
    directory: &Directory,
    dialogs: &mut Dialogs,
    navigation: &mut Navigation,
) {
    let mut new_customer = table_page::keys(ui, dialogs, search_id());
    super::header(ui, &t!("nav.customers"), None, |ui| {
        new_customer |= table_page::new_button(ui, &t!("customer.new"));
    });
    if new_customer {
        dialogs.open_new_customer();
    }
    let CustomersState { query, sort, cache } = state;
    search_field::show(
        ui,
        search_id(),
        &t!("customer.search_hint"),
        &t!("table.search_clear"),
        query,
    );
    ui.add_space(ui.spacing().item_spacing.y);
    let customers = directory.customers();
    let (rows, counts) = cache.rows_and_counts(directory, query, *sort);
    let customer = |row: usize| -> &Customer { &customers[rows[row]] };
    let empty = if query.trim().is_empty() {
        t!("customer.empty")
    } else {
        t!("table.no_match")
    };
    let columns = columns(ui.ctx());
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
            text: match column {
                Column::Bookings => counts.get(&customer(row).id).copied().unwrap_or(0).to_string(),
                _ => column_text(&customer(row).details, column).to_owned(),
            },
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
    match outcome.action {
        Some((row, RowAction::Open)) => navigation.go(Page::Customer(customer(row).id)),
        Some((row, RowAction::Edit)) => dialogs.open_edit_customer(customer(row)),
        Some((row, RowAction::Delete)) => dialogs.ask_delete_customer(customer(row)),
        None => {}
    }
}

#[cfg(test)]
mod actions_tests;
#[cfg(test)]
mod tests;
