//! The two segments of a customer's page and the table under them: their bookings, as on the Bookings page, or their
//! standalone entries.

use egui::{Id, Ui, UiBuilder};
use oh3_core::{BookingSummary, CalendarEntry, Customer, Page, clip_to_day, local};
use rust_i18n::t;

use super::state::{CustomerPageState, Segment};
use crate::calendar::format;
use crate::pages::PageContext;
use crate::pages::bookings::{self, Listing};
use crate::style::{MIN_TOUCH, ROW_HEIGHT};
use crate::widgets::list_row::{RowAction, hashed};
use crate::widgets::segmented;
use crate::widgets::table::{self, Cell, Direction, RowLabels, Sort, Table, Width};

/// Space left and right of the text of a segment.
const SEGMENT_PADDING: f32 = 16.0;

/// A column of the entries' table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EntryColumn {
    Date,
    Time,
    Studio,
    Kind,
    Title,
}

/// The entries are listed with the newest first and cannot be sorted otherwise.
const ENTRIES_ORDER: Sort<EntryColumn> = Sort {
    column: EntryColumn::Date,
    direction: Direction::Descending,
};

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
        .map(|(_, entries)| entries);
    let mut segment = state.segment;
    let shown = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        let id = Id::unique(("customer segments", customer.id));
        ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
            let bookings_label = t!("customer.tab_bookings", count = rows.len()).into_owned();
            let entries_label = entries.map_or_else(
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
            Segment::Entries => entries_table(ui, cx, customer, entries, visit),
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
    let (directory, studios, today) = (cx.directory, cx.studios, local(cx.now).0);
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
        Some((row, RowAction::Edit)) => cx.dialogs.open_edit_booking(booking(row), today, directory),
        Some((row, RowAction::Delete)) => cx.dialogs.ask_delete_booking(booking(row), directory),
    }
    outcome.gained_focus
}

/// The entries' columns: date, time, studio, type and title.
fn entry_columns(ctx: &egui::Context) -> Vec<table::Column<EntryColumn>> {
    let column = |key, title: String, width, rank| table::Column {
        key,
        title,
        width,
        rank,
        sortable: false,
        centered: false,
    };
    vec![
        column(
            EntryColumn::Date,
            t!("booking.date").into_owned(),
            Width::Fixed(bookings::date_width(ctx)),
            0,
        ),
        column(
            EntryColumn::Time,
            t!("customer.time").into_owned(),
            Width::Fixed(bookings::time_width(ctx)),
            0,
        ),
        column(
            EntryColumn::Studio,
            t!("entry.studio").into_owned(),
            Width::Share { weight: 1.0, min: 80.0 },
            1,
        ),
        column(
            EntryColumn::Kind,
            t!("entry.kind").into_owned(),
            Width::Share { weight: 1.0, min: 90.0 },
            2,
        ),
        column(
            EntryColumn::Title,
            t!("entry.title").into_owned(),
            Width::Share {
                weight: 2.0,
                min: 120.0,
            },
            0,
        ),
    ]
}

/// What a column of the entries' table says of `entry`.
fn entry_cell(entry: &CalendarEntry, column: EntryColumn, cx: &PageContext<'_>) -> Cell {
    let day = local(entry.time.start()).0;
    let text = match column {
        EntryColumn::Date => format::table_day(day),
        EntryColumn::Time => {
            let (start, end) = clip_to_day(&entry.time, day).unwrap_or_default();
            format::time_span(start, end)
        }
        EntryColumn::Studio => cx.studios.iter().find(|studio| studio.id == entry.studio).map_or_else(
            || t!("entry.studio_none").into_owned(),
            |studio| studio.name.as_str().to_owned(),
        ),
        EntryColumn::Kind => cx
            .entry_types
            .iter()
            .find(|kind| Some(kind.id) == entry.kind)
            .map_or_else(String::new, |kind| kind.name.as_str().to_owned()),
        EntryColumn::Title => entry.details.title().to_owned(),
    };
    Cell {
        text,
        ..Cell::default()
    }
}

/// The table of the customer's standalone entries, newest first; `None` while they are not known. A click opens the
/// Overview's day of the entry with its sheet. Returns whether the table gained the focus.
fn entries_table(
    ui: &mut Ui,
    cx: &mut PageContext<'_>,
    customer: &Customer,
    entries: Option<&[CalendarEntry]>,
    visit: u64,
) -> bool {
    // The worker sends them by start; the newest is first here.
    let newest_first: Vec<&CalendarEntry> = entries.unwrap_or_default().iter().rev().collect();
    let columns = entry_columns(ui.ctx());
    let empty = if entries.is_some() {
        t!("booking.no_entries")
    } else {
        t!("customer.entries_unknown")
    };
    let page = &*cx;
    let outcome = table::show(
        ui,
        &Table {
            id: "customer entries",
            columns: &columns,
            sort: ENTRIES_ORDER,
            listing: hashed(&(customer.id, visit)),
            rows: newest_first.len(),
            empty: &empty,
            row_actions: false,
        },
        |row| newest_first[row].id,
        |row, column| entry_cell(newest_first[row], column, page),
        |_| RowLabels {
            edit: String::new(),
            delete: String::new(),
        },
    );
    if let Some((row, RowAction::Open)) = outcome.action {
        let entry = newest_first[row];
        cx.calendars.overview.show_day(local(entry.time.start()).0);
        cx.navigation.go(Page::Overview);
        cx.dialogs.open_edit_entry(entry);
    }
    outcome.gained_focus
}
