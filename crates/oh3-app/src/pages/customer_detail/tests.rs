//! View tests of a customer's page, on the whole app: Wednesday 16 December 2026, 12:00 in Berlin.

use crate::app::OH3App;
use crate::settings::Settings;
use crate::store::{FakeWorker, Store, StoreCommand, StoreEvent};
use crate::test_support::{booked, coloured, customer, customer_id, entry_id, heading, id, kind, quarter, type_id};
use egui::accesskit::Role;
use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::BookingStatus::Confirmed;
use oh3_core::TypePattern;
use oh3_core::{
    BookingSummary, CalendarEntry, Customer, EntryDetails, EntryLink, Language, Page, RawDetails, StudioColor,
    TimeRange,
};

mod entry_sort;
mod facts;
mod header;
mod tables;
mod visit;

/// The default window.
const SIZE: egui::Vec2 = vec2(1200.0, 800.0);
/// The smallest window.
const SMALL: egui::Vec2 = vec2(800.0, 500.0);

/// Wednesday 16 December 2026, 12:00 in Berlin.
fn noon() -> Timestamp {
    "2026-12-16T11:00:00Z".parse().unwrap()
}

/// Anna (1) with an email and a phone, Bert (2) with nothing and the deleted Dora (3).
fn people() -> Vec<Customer> {
    let mut gone = customer(3, "Dora Gone", "", "");
    gone.archived = true;
    vec![
        customer(1, "Anna Weber", "anna@example.com", "+49 30 1234"),
        customer(2, "Bert Braun", "", ""),
        gone,
    ]
}

/// The app in `locale` and a window of `size` with studios A (blue) and B (orange), the types, `people` and `bookings`,
/// on the Overview; the commands so far are drained.
fn app(
    locale: &str,
    size: egui::Vec2,
    people: Vec<Customer>,
    bookings: Vec<BookingSummary>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(noon)
        .with_settings(Settings::default(), Language::German);
    let mut harness = Harness::builder()
        .with_size(size)
        // The booking sheet's fields scroll in an 800 point high window; its scroll bar settles in a few more frames.
        .with_max_steps(8)
        .with_context_setup(crate::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![
        coloured(1, "A", StudioColor::Blue),
        coloured(2, "B", StudioColor::Orange),
    ]));
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    worker.emit(StoreEvent::Customers(people));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();
    worker.commands();
    (harness, worker)
}

/// [`app`] on the page of customer `customer`.
fn page_at(
    locale: &str,
    size: egui::Vec2,
    customer: u128,
    people: Vec<Customer>,
    bookings: Vec<BookingSummary>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app(locale, size, people, bookings);
    harness.state_mut().go(Page::Customer(customer_id(customer)));
    harness.run();
    (harness, worker)
}

/// The page of Anna in German and the default window, with no bookings.
fn anna() -> (Harness<'static, OH3App>, FakeWorker) {
    page_at("de", SIZE, 1, people(), vec![])
}

/// The rect of the button named `label`.
fn button(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    harness.get_by_role_and_label(Role::Button, label).rect()
}

fn has_text(harness: &Harness<'static, OH3App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

/// Clicks the button `label` (in the window once) and runs the frames that follow.
fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

/// The commands the worker got since the last call, but for the watches.
fn commands(worker: &FakeWorker) -> Vec<StoreCommand> {
    let all = worker.commands();
    all.into_iter()
        .filter(|command| !matches!(command, StoreCommand::Watch(_)))
        .collect()
}

/// The rect of the node labelled `label`.
fn rect(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    harness.get_by_label(label).rect()
}

/// Scrolls by `points` (down when positive) with the mouse wheel over `at`.
fn wheel(harness: &mut Harness<'static, OH3App>, at: Pos2, points: f32) {
    harness.hover_at(at);
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run_steps(10);
    harness.run();
}
