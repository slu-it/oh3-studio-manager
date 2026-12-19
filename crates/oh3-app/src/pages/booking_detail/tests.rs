//! View tests of a booking's page, on the whole app: Wednesday 16 December 2026, 12:00 in Berlin.

use crate::app::OH3App;
use crate::test_support::{click_sidebar, sidebar_button};
use egui::accesskit::{Role, Toggled};
use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::BookingStatus::{Cancelled, Confirmed, Requested};
use oh3_core::TypePattern;
use oh3_core::{
    BookingInfo, BookingStatus, BookingSummary, CalendarEntry, Customer, CustomerDetails, EntryDetails, EntryLink,
    Language, Page, RawBooking, RawCustomer, RawDetails, StudioColor, TimeRange,
};
use oh3_ui::settings::Settings;
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent, Watch};
use oh3_ui::test_support::{
    booked, booking_id, coloured, customer, customer_id, entry_id, heading, id, kind, quarter, type_id, with_entry,
};
use rstest::rstest;

mod entries;
mod facts;
mod focus;
mod layout;
mod link;
mod navigation;
mod paid;
mod status;

/// The default window.
const SIZE: egui::Vec2 = vec2(1200.0, 800.0);
/// Where the page ends in it: above the margin around the page and the one around the app in a harness.
const BOTTOM: f32 = 800.0 - 20.0 - 8.0;
/// The day of the booking 1, in two days.
const FRIDAY: Date = date(2026, 12, 18);
/// The Berlin date of [`noon`].
const TODAY: Date = date(2026, 12, 16);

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
        // Since the booking sheet got its paid row, opening it takes more than the default 4 frames to settle.
        .with_max_steps(8)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![
        coloured(1, "A", StudioColor::Blue),
        coloured(2, "B", StudioColor::Orange),
    ]));
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    worker.emit(StoreEvent::Customers(people()));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();
    worker.commands();
    (harness, worker)
}

/// [`app`] on the page of booking 1, which is `booking`.
fn page_at(locale: &str, size: egui::Vec2, booking: BookingSummary) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app(locale, size, vec![booking]);
    // From the table: the way back leads there (opened from the Overview it would lead to the Overview).
    harness.state_mut().go(Page::Bookings);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();
    (harness, worker)
}

/// The page of booking 1, which is `booking`, in German and the default window, after the worker answered with `entries` for
/// its day and `booking_entries` for the booking; the commands so far are drained.
fn showing(
    booking: BookingSummary,
    entries: Vec<CalendarEntry>,
    booking_entries: Vec<CalendarEntry>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = page_at("de", SIZE, booking);
    answer(&mut harness, &worker, entries, booking_entries);
    worker.commands();
    (harness, worker)
}

/// The worker's answer to the watch of the page.
fn answer(
    harness: &mut Harness<'static, OH3App>,
    worker: &FakeWorker,
    entries: Vec<CalendarEntry>,
    booking_entries: Vec<CalendarEntry>,
) {
    let watch = Watch {
        calendar: Some(crate::app::calendar_wiring::with_breaks(oh3_core::day_range(FRIDAY))),
        sheet_day: None,
        booking: Some(booking_id(1)),
        customer: None,
    };
    worker.emit(StoreEvent::Entries(watch, entries));
    worker.emit(StoreEvent::BookingEntries(booking_id(1), booking_entries));
    harness.run();
}

/// Entry `n` of studio `studio` on [`FRIDAY`] from `start` to `end`, on its own, titled `title`, of the type `kind`.
fn entry(n: u128, studio: u128, start: &str, end: &str, title: &str, kind: Option<u128>) -> CalendarEntry {
    let at = |text| oh3_core::at(FRIDAY, quarter(text));
    let raw = RawDetails {
        title: title.to_owned(),
        ..RawDetails::default()
    };
    CalendarEntry {
        id: entry_id(n),
        studio: id(studio),
        kind: kind.map(type_id),
        time: TimeRange::new(at(start), at(end)).unwrap(),
        link: EntryLink::Standalone(None),
        details: EntryDetails::parse(&raw).unwrap(),
    }
}

/// `entry` as part of booking 1.
fn own(entry: CalendarEntry) -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Booking(booking_id(1)),
        ..entry
    }
}

/// The rect of the button named `label`.
fn button(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    harness.get_by_role_and_label(Role::Button, label).rect()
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
