//! The Bookings page: the bookings in a sortable table, by period, status, payment and search.

use egui::Id;
use egui_phosphor::regular::CURRENCY_EUR;
use oh3_core::{BookingSummary, Page, Studio};
use rust_i18n::t;

use super::{PageContext, table_page};
use crate::calendar::until_next_minute;
use oh3_ui::booking_status::{self, Payment, StatusSet};
use oh3_ui::directory::Directory;
use oh3_ui::format;
use oh3_ui::widgets::list_row::{RowAction, hashed};
use oh3_ui::widgets::table::{self, Cell, Icon, RowLabels, Sort, Table, Width};
use oh3_ui::widgets::{payment_filter, status_dropdown, status_filter};
use oh3_ui::widgets::{search_field, segmented};
pub(in crate::pages) use rows::{Column, Listing, Period, RowCache};
pub(in crate::pages) use widths::{date_width, time_width, title_width};

/// Space left and right of the text of a period's segment.
const SEGMENT_PADDING: f32 = 16.0;

mod rows;
mod widths;

/// What the page keeps while another page is shown: the period, the status and payment filters and the search text, the
/// order and the rows worked out for them. The table keeps its scroll position by its own id.
#[derive(Debug)]
pub(crate) struct BookingsState {
    listing: Listing,
    sort: Sort<Column>,
    cache: RowCache,
}

impl Default for BookingsState {
    /// Upcoming bookings of every status but Cancelled, by date.
    fn default() -> Self {
        let listing = Listing {
            status: StatusSet::default_filter(),
            ..Listing::default()
        };
        Self {
            sort: listing.period.sort(),
            listing,
            cache: RowCache::default(),
        }
    }
}

impl BookingsState {
    /// How many times the rows were worked out.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> u32 {
        self.cache.computed()
    }
}

/// The search field's id, which Cmd/Ctrl+F focuses.
fn search_id() -> Id {
    Id::unique("bookings_search")
}

/// The columns, in the order they show: the status and whether it is paid as icons alone and the date as wide as its
/// widest text, the people as wide as their title, and the rest of the room shared by the customer (`with_customer`: not
/// on that customer's own page, where the title is never dropped), the title and the entries.
pub(in crate::pages) fn columns(ctx: &egui::Context, with_customer: bool) -> Vec<table::Column<Column>> {
    let column = |key, title: String, width, rank, centered| table::Column {
        key,
        title,
        width,
        rank,
        sortable: true,
        centered,
    };
    let title_width = |title: &str| Width::Fixed(widths::title_width(ctx, title));
    let status = t!("booking.status_title").into_owned();
    let people = t!("booking.people").into_owned();
    let paid = t!("booking.paid").into_owned();
    let all = [
        column(Column::Status, status.clone(), title_width(&status), 0, true),
        column(Column::Paid, paid.clone(), title_width(&paid), 2, true),
        column(
            Column::Date,
            t!("booking.date").into_owned(),
            Width::Fixed(widths::date_width(ctx)),
            0,
            false,
        ),
        column(
            Column::Customer,
            t!("customer.field").into_owned(),
            Width::Share {
                weight: 2.2,
                min: 100.0,
            },
            0,
            false,
        ),
        column(
            Column::Title,
            t!("booking.title").into_owned(),
            Width::Share { weight: 1.6, min: 90.0 },
            // Without the customer column the title takes the customer's place: the last share column to go.
            if with_customer { 3 } else { 0 },
            false,
        ),
        column(Column::People, people.clone(), title_width(&people), 4, false),
        column(
            Column::Entries,
            t!("booking.entries").into_owned(),
            Width::Share {
                weight: 3.2,
                min: 150.0,
            },
            1,
            false,
        ),
    ];
    all.into_iter()
        .filter(|column| with_customer || column.key != Column::Customer)
        .collect()
}

/// The text of a column's cell for `summary`; a cancelled booking's whole row is weak.
pub(in crate::pages) fn cell(
    summary: &BookingSummary,
    column: Column,
    directory: &Directory,
    studios: &[Studio],
) -> Cell {
    let booking = &summary.booking;
    let weak = !booking.status.occupies();
    match column {
        // The icon alone: its name is the row's accessible name and the hover text.
        Column::Status => Cell {
            text: String::new(),
            icon: Some(Icon {
                glyph: booking_status::glyph(booking.status),
                name: booking_status::name(booking.status),
            }),
            weak,
        },
        // The euro icon alone when paid; unpaid has no icon (an empty glyph) but its name, for the hover and the row.
        Column::Paid => Cell {
            text: String::new(),
            icon: Some(Icon {
                glyph: if booking.paid { CURRENCY_EUR } else { "" },
                name: if booking.paid {
                    t!("booking.paid").into_owned()
                } else {
                    t!("booking.unpaid").into_owned()
                },
            }),
            weak,
        },
        Column::Date => Cell {
            text: format::table_day(booking.day),
            weak,
            ..Cell::default()
        },
        Column::Customer => Cell {
            text: rows::customer_text(directory, summary),
            weak,
            ..Cell::default()
        },
        Column::Title => Cell {
            text: booking.details.title().to_owned(),
            weak,
            ..Cell::default()
        },
        Column::People => Cell {
            text: booking.details.people().map_or_default(|people| people.to_string()),
            weak,
            ..Cell::default()
        },
        Column::Entries => match rows::entries_text(&summary.entries, booking.day, studios) {
            Some(text) => Cell {
                text,
                weak,
                ..Cell::default()
            },
            None => Cell {
                text: t!("booking.no_entries").into_owned(),
                weak: true,
                ..Cell::default()
            },
        },
    }
}

/// What the table says when it has no rows: that no status is ticked, nothing found for a search, a payment filter or a
/// status filter (other statuses than the page starts with), else what the period lacks.
fn empty_text(listing: &Listing) -> String {
    if listing.status == StatusSet::NONE {
        return t!("booking.no_status_selected").into_owned();
    }
    if listing.status != StatusSet::default_filter()
        || listing.payment != Payment::All
        || !listing.query.trim().is_empty()
    {
        return t!("table.no_match").into_owned();
    }
    match listing.period {
        Period::Upcoming => t!("booking.empty_upcoming"),
        Period::Past => t!("booking.empty_past"),
        Period::All => t!("booking.empty"),
    }
    .into_owned()
}

/// The accessible names of a row's pencil and trash: the booking by its customer and day.
pub(in crate::pages) fn labels(summary: &BookingSummary, directory: &Directory) -> RowLabels {
    let customer = rows::customer_text(directory, summary);
    let date = format::day_label(summary.booking.day);
    RowLabels {
        edit: t!("booking.edit_label", customer = customer, date = date).into_owned(),
        delete: t!("booking.delete_label", customer = customer, date = date).into_owned(),
    }
}

/// The period control and the status and payment filters, side by side; in a narrow window the filters wrap below the
/// control.
fn controls(ui: &mut egui::Ui, listing: &mut Listing, sort: &mut Sort<Column>) {
    ui.horizontal_wrapped(|ui| {
        let options = [
            (Period::Upcoming, t!("booking.upcoming").into_owned()),
            (Period::Past, t!("booking.past").into_owned()),
            (Period::All, t!("booking.all").into_owned()),
        ];
        let mut period = listing.period;
        if segmented::show_fitted(ui, "period", &options, &mut period, SEGMENT_PADDING) {
            listing.period = period;
            *sort = period.sort();
        }
        status_filter::show(
            ui,
            Id::unique("bookings_status"),
            status_dropdown::WIDTH,
            &mut listing.status,
        );
        payment_filter::show(
            ui,
            Id::unique("bookings_payment"),
            status_dropdown::WIDTH,
            &mut listing.payment,
        );
    });
}

/// Draws the page.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut PageContext<'_>) {
    let (directory, studios, now) = (cx.directory, cx.studios, cx.now);
    let (state, dialogs) = (&mut *cx.bookings, &mut *cx.dialogs);
    let mut new_booking = table_page::keys(ui, dialogs, search_id());
    super::header(ui, &t!("nav.bookings"), None, |ui| {
        new_booking |= table_page::new_button(ui, &t!("booking.new"));
    });
    // Today follows the clock: a frame a minute at the latest, so that the lists move on at midnight.
    ui.ctx().request_repaint_after(until_next_minute(now));
    let today = oh3_core::local(now).0;
    if new_booking {
        dialogs.open_new_booking(today);
    }
    let BookingsState { listing, sort, cache } = state;
    // A click beside an open filter closes it and is none on the table under it. Read before that closes the list.
    let list_open = egui::Popup::is_any_open(ui.ctx());
    controls(ui, listing, sort);
    ui.add_space(ui.spacing().item_spacing.y);
    search_field::show(
        ui,
        search_id(),
        &t!("booking.search_hint"),
        &t!("table.search_clear"),
        &mut listing.query,
    );
    ui.add_space(ui.spacing().item_spacing.y);
    let bookings = directory.bookings();
    let rows = cache.rows(directory, today, listing, *sort);
    let booking = |row: usize| -> &BookingSummary { &bookings[rows[row]] };
    let empty = empty_text(listing);
    let columns = columns(ui.ctx(), true);
    let outcome = table::show(
        ui,
        &Table {
            id: "bookings",
            columns: &columns,
            sort: *sort,
            listing: hashed(&*listing),
            rows: rows.len(),
            empty: &empty,
            row_actions: true,
        },
        |row| booking(row).booking.id,
        |row, column| cell(booking(row), column, directory, studios),
        |row| labels(booking(row), directory),
    );
    if list_open {
        return;
    }
    if let Some(next) = outcome.sort {
        *sort = next;
    }
    match outcome.action {
        None => {}
        Some((row, RowAction::Open)) => cx.navigation.go(Page::Booking(booking(row).booking.id)),
        Some((row, RowAction::Edit)) => dialogs.open_edit_booking(booking(row)),
        Some((row, RowAction::Delete)) => dialogs.ask_delete_booking(booking(row), directory),
    }
}

#[cfg(test)]
mod tests;
