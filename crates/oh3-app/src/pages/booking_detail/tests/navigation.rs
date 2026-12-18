//! The way to a booking's page and back, its title, and what happens when the booking goes away.

use super::*;

// The default window is too narrow for the People column.
const ROW: &str = "Bestätigt, Nicht bezahlt, Fr., 18.12.2026, Anna Weber, Hochzeit, A 10:00–12:00";
const BACK: &str = "Zurück zu Buchungen";

/// Anna's booking with an entry and Bert's of the past.
fn two() -> Vec<BookingSummary> {
    vec![
        with_entry(hochzeit(), 1, 10, 12),
        booked(2, 2, date(2026, 12, 2), Requested, "", ""),
    ]
}

#[test]
fn a_row_of_the_table_opens_the_bookings_page_and_the_sidebar_stays_on_the_bookings() {
    let (mut harness, _worker) = app("de", SIZE, two());
    click_sidebar(&mut harness, "Buchungen");

    click(&mut harness, ROW);

    assert_eq!(heading(&harness), "Hochzeit");
    let row = sidebar_button(&harness, "Buchungen").accesskit_node().toggled();
    assert_eq!(row, Some(Toggled::True));
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[rstest]
#[case::its_title("de", booked(1, 1, FRIDAY, Confirmed, "Hochzeit", ""), "Hochzeit")]
#[case::else_the_customer("de", booked(1, 2, FRIDAY, Confirmed, "", ""), "Bert Braun")]
#[case::a_deleted_customer("de", booked(1, 3, FRIDAY, Confirmed, "", ""), "Dora Gone (gelöscht)")]
#[case::a_deleted_customer_in_english("en", booked(1, 3, FRIDAY, Confirmed, "", ""), "Dora Gone (deleted)")]
#[case::a_customer_still_to_come("de", booked(1, 9, FRIDAY, Confirmed, "", ""), "–")]
fn the_page_is_titled_by_the_booking_or_its_customer(
    #[case] locale: &str,
    #[case] booking: BookingSummary,
    #[case] title: &str,
) {
    let (harness, _worker) = page_at(locale, SIZE, booking);

    assert_eq!(heading(&harness), title);
}

#[rstest]
#[case::german("de", BACK, "Buchungen")]
#[case::english("en", "Back to Bookings", "Bookings")]
fn the_button_above_the_title_leads_back_to_the_table(#[case] locale: &str, #[case] back: &str, #[case] table: &str) {
    let (mut harness, _worker) = page_at(locale, SIZE, hochzeit());
    let button = harness.get_by_role_and_label(Role::Button, back).rect();
    assert!(button.bottom() <= harness.get_by_role(Role::Heading).rect().top());
    assert!(button.width() >= 44.0 && button.height() >= 44.0, "{button:?}");

    click(&mut harness, back);

    assert_eq!(heading(&harness), table);
}

#[test]
fn the_table_is_as_it_was_left() {
    let (mut harness, _worker) = app("de", SIZE, two());
    click_sidebar(&mut harness, "Buchungen");
    click(&mut harness, "Vergangen");
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("bert");
    harness.run();

    click(
        &mut harness,
        "Angefragt, Nicht bezahlt, Mi., 2.12.2026, Bert Braun, Noch keine Termine",
    );
    assert_eq!(heading(&harness), "Bert Braun");
    click(&mut harness, BACK);

    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("bert"));
    let period = harness.get_by_role_and_label(Role::Button, "Vergangen");
    assert_eq!(period.accesskit_node().toggled(), Some(Toggled::True));
}

#[rstest]
#[case::this_one(&[2], "Buchungen")]
#[case::another_one(&[1], "Hochzeit")]
fn a_booking_deleted_while_its_page_is_open_leads_to_the_table(#[case] left: &[u128], #[case] title: &str) {
    let (mut harness, worker) = app("de", SIZE, two());
    harness.state_mut().go(Page::Bookings);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    let mut bookings = two();
    bookings.retain(|summary| left.iter().any(|&n| summary.booking.id == booking_id(n)));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();

    assert_eq!(heading(&harness), title);
}
