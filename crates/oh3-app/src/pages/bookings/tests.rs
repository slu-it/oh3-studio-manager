//! View tests of the Bookings page, on the whole app: the table, the period, the filter and the search.

use crate::app::OH3App;
use crate::test_support::{click_sidebar, content_buttons, week_settings};
use egui::accesskit::{Role, Toggled};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::Timestamp;
use jiff::civil::date;
use oh3_core::BookingStatus::{Cancelled, Confirmed, Done, Editing, Requested};
use oh3_core::{BookingSummary, Customer};
use oh3_ui::store::{FakeWorker, Store, StoreEvent};
use oh3_ui::test_support::{booked, customer, heading, studio, with_entry};

mod columns;
mod filter;
mod page;
mod payment;
mod sheets;
mod state;

/// A window wide enough for all seven columns.
pub(super) const WIDE: egui::Vec2 = vec2(1280.0, 800.0);

/// Wednesday 16 December 2026, 12:00 in Berlin.
pub(super) fn noon() -> Timestamp {
    "2026-12-16T11:00:00Z".parse().unwrap()
}

pub(super) const HOCHZEIT: &str =
    "Bestätigt, Nicht bezahlt, Mi., 16.12.2026, Anna Weber, Hochzeit, 4, Studio 1 10:00–12:00, Studio 2 14:00–15:00";
pub(super) const ANGEFRAGT: &str = "Angefragt, Nicht bezahlt, So., 20.12.2026, Bert Braun, Noch keine Kalendereinträge";
pub(super) const WEIHNACHT: &str =
    "Nachbearbeitung, Nicht bezahlt, Do., 24.12.2026, Bert Braun, Weihnacht, 12, Studio 1 09:00–10:00";
pub(super) const PORTRAETS: &str =
    "Abgeschlossen, Nicht bezahlt, Do., 10.12.2026, Anna Weber, Porträts, 2, Noch keine Kalendereinträge";
pub(super) const ALT: &str =
    "Storniert, Nicht bezahlt, Sa., 5.12.2026, Dora Gone (gelöscht), Alt, Noch keine Kalendereinträge";
/// The five rows' names in the order of their ids.
pub(super) const ALL: [&str; 5] = [HOCHZEIT, ANGEFRAGT, WEIHNACHT, PORTRAETS, ALT];

/// Anna (1), Bert (2) and the deleted Dora (3).
pub(super) fn people() -> Vec<Customer> {
    let mut gone = customer(3, "Dora Gone", "", "");
    gone.archived = true;
    vec![
        customer(1, "Anna Weber", "", ""),
        customer(2, "Bert Braun", "", ""),
        gone,
    ]
}

/// Today (the 16th) and the 20th and 24th, and the 10th and the 5th in the past; their ids are 1, 2, 5, 3 and 4.
pub(super) fn bookings() -> Vec<BookingSummary> {
    let hochzeit = booked(1, 1, date(2026, 12, 16), Confirmed, "Hochzeit", "4");
    vec![
        // The entries come in the wrong order.
        with_entry(with_entry(hochzeit, 2, 14, 15), 1, 10, 12),
        booked(2, 2, date(2026, 12, 20), Requested, "", ""),
        booked(3, 1, date(2026, 12, 10), Done, "Porträts", "2"),
        booked(4, 3, date(2026, 12, 5), Cancelled, "Alt", ""),
        with_entry(booked(5, 2, date(2026, 12, 24), Editing, "Weihnacht", "12"), 1, 9, 10),
    ]
}

/// The app on `size`, today the 16th at noon, with the customers and `bookings` confirmed and the Bookings page open.
pub(super) fn page_at(
    locale: &str,
    size: egui::Vec2,
    bookings: Vec<BookingSummary>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    page_of(locale, size, bookings, people())
}

/// [`page_at`] with other `customers`.
pub(super) fn page_of(
    locale: &str,
    size: egui::Vec2,
    bookings: Vec<BookingSummary>,
    customers: Vec<Customer>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_settings(week_settings(), oh3_core::Language::German)
        .with_clock(noon);
    let mut harness = Harness::builder()
        .with_size(size)
        // Since the booking sheet got its paid row, opening it takes more than the default 4 frames to settle.
        .with_max_steps(8)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![studio(1, "Studio 1"), studio(2, "Studio 2")]));
    worker.emit(StoreEvent::Customers(customers));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();
    click_sidebar(&mut harness, if locale == "de" { "Buchungen" } else { "Bookings" });
    worker.commands();
    (harness, worker)
}

pub(super) fn page() -> (Harness<'static, OH3App>, FakeWorker) {
    page_at("de", WIDE, bookings())
}

/// Which of the `labels` are buttons in the content area, top to bottom.
pub(super) fn shown(harness: &Harness<'static, OH3App>, labels: &[&str]) -> Vec<String> {
    let mut found: Vec<(f32, String)> = labels
        .iter()
        .flat_map(|label| {
            content_buttons(harness, label)
                .into_iter()
                .map(move |node| (node.rect().top(), (*label).to_owned()))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

/// Which of the five rows show, top to bottom.
pub(super) fn rows(harness: &Harness<'static, OH3App>) -> Vec<String> {
    shown(harness, &ALL)
}

pub(super) fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

pub(super) fn has_text(harness: &Harness<'static, OH3App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

/// The names of the content buttons among `labels` that are the selected one of a segmented control.
pub(super) fn selected(harness: &Harness<'static, OH3App>, labels: &[&str]) -> Vec<String> {
    labels
        .iter()
        .filter(|label| {
            content_buttons(harness, label)
                .iter()
                .any(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        })
        .map(|label| (*label).to_owned())
        .collect()
}

pub(super) fn heading_and_actions(harness: &Harness<'static, OH3App>) -> (String, Vec<String>) {
    let actions = ["Neue Buchung", "New booking"]
        .iter()
        .filter(|label| !content_buttons(harness, label).is_empty())
        .map(|label| (*label).to_owned())
        .collect();
    (heading(harness), actions)
}

/// The payment filter's accessible name at the start.
pub(super) const ANY: &str = "Zahlung: Alle Zahlungen";

/// Opens the list of the status filter, the first dropdown of the page.
pub(super) fn open_status_filter(harness: &mut Harness<'static, OH3App>) {
    harness
        .query_all_by_role(Role::ComboBox)
        .next()
        .expect("the status filter")
        .click();
    harness.run();
}

/// The status filter's accessible name at the start: every status but Cancelled.
pub(super) const FOUR: &str = "Status: Angefragt, Bestätigt, Nachbearbeitung, Abgeschlossen";

/// Ticks or unticks `status` in the status filter and closes its list with Escape.
pub(super) fn toggle_status(harness: &mut Harness<'static, OH3App>, status: &str) {
    open_status_filter(harness);
    harness.get_by_role_and_label(Role::CheckBox, status).click();
    harness.run();
    oh3_ui::test_support::press(harness, egui::Key::Escape);
    assert!(
        harness.query_by_role_and_label(Role::CheckBox, status).is_none(),
        "setup: the list closed"
    );
}

/// The accessible names of the dropdowns in the content area.
pub(super) fn combos(harness: &Harness<'static, OH3App>) -> Vec<String> {
    harness
        .query_all_by_role(Role::ComboBox)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// The hint of the search field, if the page has one.
pub(super) fn hint(harness: &Harness<'static, OH3App>) -> Option<String> {
    let field = harness.query_by_role(Role::TextInput)?;
    field.accesskit_node().placeholder().map(str::to_owned)
}

/// The role of what has the keyboard focus.
// The method path clippy suggests is not general enough over the node's lifetime and does not compile.
#[allow(clippy::redundant_closure_for_method_calls)]
pub(super) fn focused_role(harness: &Harness<'static, OH3App>) -> Option<Role> {
    harness
        .query_by(|node| node.is_focused())
        .map(|node| node.accesskit_node().role())
}
