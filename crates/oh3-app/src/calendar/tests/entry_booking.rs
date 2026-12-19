//! An entry and its booking in the app: from a block to the booking's page.

use super::drag_entry::app_showing;
use super::*;
use crate::app::OH3App;
use crate::test_support::content_buttons;
use oh3_core::{BookingId, BookingStatus, EntryLink, Page};
use oh3_ui::store::{FakeWorker, StoreCommand, StoreEvent};
use oh3_ui::test_support::{booked, customer, heading, press};

const BLOCK: &str = "Shooting, 10:00–12:00, B, Event, Buchung bestätigt";
const OPEN: &str = "Zur Buchung";

/// The app in the week of [`TODAY`] with "Shooting" on it, part of Anna's booking 5, "Hochzeit".
fn app() -> (Harness<'static, OH3App>, FakeWorker) {
    let shooting = CalendarEntry {
        link: EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5))),
        ..super::drag_entry::shooting()
    };
    let (mut harness, worker) = app_showing(vec![shooting]);
    let booking = booked(5, 1, TODAY, BookingStatus::Confirmed, "Hochzeit", "");
    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna", "", "")]));
    worker.emit(StoreEvent::Bookings(vec![booking]));
    harness.run();
    (harness, worker)
}

/// The value of the title field of the open sheet.
fn title(harness: &Harness<'static, OH3App>) -> Option<String> {
    harness.get_by_role_and_label(Role::TextInput, "Titel").value()
}

#[rstest::rstest]
#[case::by_a_click(None)]
#[case::by_enter(Some(egui::Key::Enter))]
#[case::by_space(Some(egui::Key::Space))]
fn opening_an_entrys_booking_leads_to_the_bookings_own_page(#[case] key: Option<egui::Key>) {
    let (mut harness, worker) = app();
    content_buttons(&harness, BLOCK)[0].click();
    harness.run();
    assert_eq!(title(&harness).as_deref(), Some("Shooting"), "setup");

    if let Some(key) = key {
        harness.get_by_role_and_label(Role::Button, OPEN).focus();
        harness.run();
        press(&mut harness, key);
    } else {
        click(&mut harness, OPEN);
    }

    assert_eq!(heading(&harness), "Hochzeit");
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet is open");
    let sent = worker.commands();
    assert!(
        sent.iter().all(|command| matches!(command, StoreCommand::Watch(_))),
        "{sent:?}"
    );
    // Opened on the Overview: its way back leads there, and the sidebar keeps it selected.
    harness.get_by_role_and_label(Role::Button, "Zurück zur Übersicht");
    assert_eq!(
        crate::test_support::sidebar_button(&harness, "Übersicht")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // Back on the Overview nothing is left to open.
    crate::test_support::click_sidebar(&mut harness, "Übersicht");
    assert_eq!(heading(&harness), "Übersicht");
    assert!(!harness.state_mut().dialogs_mut().is_open());
}

#[test]
fn an_entrys_booking_opened_on_a_studios_page_leads_back_to_the_bookings() {
    let (mut harness, _worker) = app();
    harness.state_mut().go(Page::Studio(oh3_ui::test_support::id(2)));
    harness.run();
    content_buttons(&harness, BLOCK)[0].click();
    harness.run();

    click(&mut harness, OPEN);

    assert_eq!(heading(&harness), "Hochzeit");
    harness.get_by_role_and_label(Role::Button, "Zurück zu Buchungen");
    click(&mut harness, "Zurück zu Buchungen");
    assert_eq!(heading(&harness), "Buchungen");
}
