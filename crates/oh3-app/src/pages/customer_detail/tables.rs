//! The two segments of a customer's page and the table under them: their bookings, as on the Bookings page, or their
//! entries.

use egui::{Id, Ui, UiBuilder};
use oh3_core::{BookingSummary, CalendarEntry, Customer, Page, local};
use rust_i18n::t;

use super::entries::{Facts, Row, cell, columns, order};
use super::state::{CustomerPageState, Segment};
use crate::pages::PageContext;
use crate::pages::bookings::{self, Listing};
use oh3_ui::style::{MIN_TOUCH, ROW_HEIGHT};
use oh3_ui::widgets::list_row::{RowAction, hashed};
use oh3_ui::widgets::segmented;
use oh3_ui::widgets::table::{self, RowLabels, Table};

/// Space left and right of the text of a segment.
const SEGMENT_PADDING: f32 = 16.0;

/// The least height of what [`show`] draws: the segments, the space under them, the titles and three rows.
pub(super) fn least_height(ui: &Ui) -> f32 {
    // egui's space after the segments and as much again.
    let space = 2.0 * ui.spacing().item_spacing.y;
    MIN_TOUCH + space + MIN_TOUCH + 3.0 * ROW_HEIGHT
}

/// Draws the segments and the table under them in `rect`.
pub(super) fn show(ui: &mut Ui, cx: &mut PageContext<'_>, customer: &Customer, rect: egui::Rect) {
    let directory = cx.directory;
    let today = local(cx.now).0;
    let listing = CustomerPageState::listing(customer.id);
    let state = &mut *cx.customer_page;
    let visit = state.visit();
    let sort = state.sort;
    let bookings = directory.bookings();
    let rows = state.cache.rows(directory, today, &listing, sort).to_vec();
    // `Some` only for the entries of this customer: the list of another one, read before the page opened, is not theirs.
    let entries = cx
        .customer_entries
        .filter(|(whose, _)| *whose == customer.id)
        // Not those of a booking that is cancelled by now: the next list from the worker leaves them out too, but it
        // comes after the booking's new status, or not at all if reading it fails.
        .map(|(_, entries)| -> Vec<&CalendarEntry> {
            entries
                .iter()
                .filter(|entry| directory.shows(entry.link, None))
                .collect()
        });
    let mut segment = state.segment;
    let shown = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        let id = Id::unique(("customer segments", customer.id));
        ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
            let bookings_label = t!("customer.tab_bookings", count = rows.len()).into_owned();
            let entries_label = entries.as_ref().map_or_else(
                || t!("booking.entries").into_owned(),
                |entries| t!("customer.tab_entries", count = entries.len()).into_owned(),
            );
            let options = [(Segment::Bookings, bookings_label), (Segment::Entries, entries_label)];
            segmented::show_fitted(ui, "customer_segments", &options, &mut segment, SEGMENT_PADDING);
        });
        ui.add_space(ui.spacing().item_spacing.y);
        // The table fills what is left of the rect.
        let body = egui::Rect::from_min_max(ui.cursor().min, rect.max);
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| match segment {
            Segment::Bookings => bookings_table(ui, cx, &listing, &rows, bookings, visit),
            Segment::Entries => entries_table(ui, cx, customer, entries.as_deref(), visit),
        })
        .inner
    });
    cx.customer_page.segment = segment;
    // The table brings what gets the focus into its own view and keeps the request for itself: the page, which may be
    // scrolled so that part of the table is out of its view, gets none.
    if shown.inner {
        ui.scroll_to_rect(rect, None);
    }
}

/// The table of the bookings at `rows` (places in `bookings`). Returns whether it gained the focus.
fn bookings_table(
    ui: &mut Ui,
    cx: &mut PageContext<'_>,
    listing: &Listing,
    rows: &[usize],
    bookings: &[BookingSummary],
    visit: u64,
) -> bool {
    let (directory, studios) = (cx.directory, cx.studios);
    let sort = cx.customer_page.sort;
    let booking = |row: usize| -> &BookingSummary { &bookings[rows[row]] };
    let columns = bookings::columns(ui.ctx(), false);
    let empty = t!("booking.empty");
    let outcome = table::show(
        ui,
        &Table {
            id: "customer bookings",
            columns: &columns,
            sort,
            listing: hashed(&(listing, visit)),
            rows: rows.len(),
            empty: &empty,
            row_actions: true,
        },
        |row| booking(row).booking.id,
        |row, column| bookings::cell(booking(row), column, directory, studios),
        |row| bookings::labels(booking(row), directory),
    );
    if let Some(next) = outcome.sort {
        cx.customer_page.sort = next;
    }
    match outcome.action {
        None => {}
        Some((row, RowAction::Open)) => cx.navigation.go(Page::Booking(booking(row).booking.id)),
        Some((row, RowAction::Edit)) => cx.dialogs.open_edit_booking(booking(row)),
        Some((row, RowAction::Delete)) => cx.dialogs.ask_delete_booking(booking(row), directory),
    }
    outcome.gained_focus
}

/// The table of the customer's entries, their own and those of their bookings, in the order `sort` asks for (newest first
/// at the start of a visit); `None` while they are not known. A click opens the Overview's day of the entry with its sheet.
/// Returns whether the table gained the focus.
fn entries_table(
    ui: &mut Ui,
    cx: &mut PageContext<'_>,
    customer: &Customer,
    entries: Option<&[&CalendarEntry]>,
    visit: u64,
) -> bool {
    let sort = cx.customer_page.entries_sort;
    let (directory, studios, kinds) = (cx.directory, cx.studios, cx.entry_types);
    let shown = entries.unwrap_or_default();
    let facts: Vec<Facts<'_>> = shown
        .iter()
        .map(|entry| Facts::of(entry, directory, studios, kinds))
        .collect();
    let keyed: Vec<Row<'_>> = shown
        .iter()
        .zip(&facts)
        .map(|(entry, facts)| Row {
            id: entry.id,
            start: entry.time.start(),
            facts: facts.clone(),
        })
        .collect();
    // The places in `shown`, in the order of the rows.
    let places = order(&keyed, sort);
    let columns = columns(ui.ctx());
    let empty = if entries.is_some() {
        t!("booking.no_entries")
    } else {
        t!("customer.entries_unknown")
    };
    let outcome = table::show(
        ui,
        &Table {
            id: "customer entries",
            columns: &columns,
            sort,
            listing: hashed(&(customer.id, visit)),
            rows: places.len(),
            empty: &empty,
            row_actions: false,
        },
        |row| shown[places[row]].id,
        |row, column| cell(shown[places[row]], &facts[places[row]], column),
        |_| RowLabels {
            edit: String::new(),
            delete: String::new(),
        },
    );
    if let Some(next) = outcome.sort {
        cx.customer_page.entries_sort = next;
    }
    if let Some((row, RowAction::Open)) = outcome.action {
        let entry = shown[places[row]];
        let overview = &mut cx.calendars.overview;
        overview.show_day(local(entry.time.start()).0);
        overview.show_studios([entry.studio]);
        cx.navigation.go(Page::Overview);
        cx.dialogs.open_edit_entry(entry);
    }
    outcome.gained_focus
}
