//! View tests of a booking's page, on the whole app: Wednesday 16 December 2026, 12:00 in Berlin.

use crate::app::OH3App;
use crate::settings::Settings;
use crate::store::{FakeWorker, Store, StoreEvent};
use crate::test_support::{
    booked, booking_id, click_sidebar, coloured, customer, heading, kind, sidebar_button, with_entry,
};
use egui::accesskit::{Role, Toggled};
use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::BookingStatus::{Confirmed, Requested};
use oh3_core::{BookingInfo, BookingSummary, Customer, Language, Page, RawBooking, StudioColor};
use rstest::rstest;

mod facts;
mod navigation;

/// The default window.
const SIZE: egui::Vec2 = vec2(1200.0, 800.0);
/// The day of the booking 1, in two days.
const FRIDAY: Date = date(2026, 12, 18);

/// Wednesday 16 December 2026, 12:00 in Berlin.
fn noon() -> Timestamp {
    "2026-12-16T11:00:00Z".parse().unwrap()
}

/// Anna (1), Bert (2) and the deleted Dora (3).
fn people() -> Vec<Customer> {
    let mut gone = customer(3, "Dora Gone", "", "");
    gone.archived = true;
    vec![
        customer(1, "Anna Weber", "", ""),
        customer(2, "Bert Braun", "", ""),
        gone,
    ]
}

/// Anna's confirmed booking 1 on [`FRIDAY`], "Hochzeit", with 4 people and no entries.
fn hochzeit() -> BookingSummary {
    booked(1, 1, FRIDAY, Confirmed, "Hochzeit", "4")
}

/// The app in `locale` and a window of `size` with studios A (blue) and B (orange), the types and people above and
/// `bookings` confirmed, on the Overview in the Day mode; the commands so far are drained.
fn app(locale: &str, size: egui::Vec2, bookings: Vec<BookingSummary>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(noon)
        .with_settings(Settings::default(), Language::German);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(crate::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![
        coloured(1, "A", StudioColor::Blue),
        coloured(2, "B", StudioColor::Orange),
    ]));
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", false)]));
    worker.emit(StoreEvent::Customers(people()));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();
    worker.commands();
    (harness, worker)
}

/// [`app`] on the page of booking 1, which is `booking`.
fn page_at(locale: &str, size: egui::Vec2, booking: BookingSummary) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app(locale, size, vec![booking]);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();
    (harness, worker)
}

/// `booking` with the note `note`.
fn with_note(mut booking: BookingSummary, note: &str) -> BookingSummary {
    let mut raw = RawBooking::from(&booking.booking.details);
    note.clone_into(&mut raw.note);
    booking.booking.details = BookingInfo::parse(&raw).unwrap();
    booking
}

/// The rect of the node labelled `label`.
fn rect(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    harness.get_by_label(label).rect()
}

fn has_text(harness: &Harness<'static, OH3App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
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

/// Clicks the button `label` (in the window once) and runs the frames that follow.
fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}
