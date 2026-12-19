//! The way to a booking's page and back, its title, and what happens when the booking goes away.

use super::*;
use egui_phosphor::regular::CARET_LEFT;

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
        "Angefragt, Nicht bezahlt, Mi., 2.12.2026, Bert Braun, Noch keine Kalendereinträge",
    );
    assert_eq!(heading(&harness), "Bert Braun");
    click(&mut harness, BACK);

    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("bert"));
    let period = harness.get_by_role_and_label(Role::Button, "Vergangen");
    assert_eq!(period.accesskit_node().toggled(), Some(Toggled::True));
}

#[rstest]
#[case::from_the_table_this_one(Page::Bookings, &[2], "Buchungen")]
#[case::from_the_table_another_one(Page::Bookings, &[1], "Hochzeit")]
#[case::from_the_overview_this_one(Page::Overview, &[2], "Übersicht")]
#[case::from_the_overview_another_one(Page::Overview, &[1], "Hochzeit")]
fn a_booking_deleted_while_its_page_is_open_leads_to_its_way_back(
    #[case] from: Page,
    #[case] left: &[u128],
    #[case] title: &str,
) {
    let (mut harness, worker) = app("de", SIZE, two());
    harness.state_mut().go(from);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    let mut bookings = two();
    bookings.retain(|summary| left.iter().any(|&n| summary.booking.id == booking_id(n)));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();

    assert_eq!(heading(&harness), title);
}

/// The texts painted inside `rect` in the last frame.
fn painted_in(harness: &Harness<'static, OH3App>, rect: Rect) -> Vec<String> {
    oh3_ui::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if rect.contains(text.pos) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case::german("de", "Zurück zur Übersicht", "Übersicht")]
#[case::english("en", "Back to Overview", "Overview")]
fn a_booking_opened_from_the_overview_has_the_overview_as_its_way_back(
    #[case] locale: &str,
    #[case] back: &str,
    #[case] overview: &str,
) {
    let (mut harness, _worker) = app(locale, SIZE, two());
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    let button = harness.get_by_role_and_label(Role::Button, back).rect();
    assert!(button.bottom() <= harness.get_by_role(Role::Heading).rect().top());
    assert!(button.width() >= 44.0 && button.height() >= 44.0, "{button:?}");
    let painted = painted_in(&harness, button);
    assert_eq!(painted.len(), 1, "{painted:?}");
    assert!(painted[0].ends_with(&format!(" {overview}")), "{painted:?}");
    assert!(sidebar_selected(&harness, overview), "the Overview is not selected");

    click(&mut harness, back);

    assert_eq!(harness.state().navigation().page(), Page::Overview);
}

/// Whether the sidebar's row `label` is selected.
fn sidebar_selected(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    sidebar_button(harness, label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_button_keeps_its_id_whichever_page_it_leads_to() {
    let button_id = |from: Page| {
        let (mut harness, _worker) = app("de", SIZE, two());
        harness.state_mut().go(from);
        harness.state_mut().go(Page::Booking(booking_id(1)));
        harness.run();
        let label = if from == Page::Overview {
            "Zurück zur Übersicht"
        } else {
            BACK
        };
        harness.get_by_role_and_label(Role::Button, label).accesskit_node().id()
    };

    assert_eq!(button_id(Page::Overview), button_id(Page::Bookings));
}

/// The page of booking 1 opened from the page of customer `from` (Anna is 1, Bert 2, 9 is not known yet).
fn page_from_customer(locale: &str, size: egui::Vec2, from: u128) -> Harness<'static, OH3App> {
    let (mut harness, _worker) = app(locale, size, two());
    harness.state_mut().go(Page::Customer(customer_id(from)));
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();
    harness
}

#[rstest]
#[case::german("de", "Zurück zu Anna Weber", "Kunden")]
#[case::english("en", "Back to Anna Weber", "Customers")]
fn a_booking_opened_from_a_customer_has_that_customer_as_its_way_back(
    #[case] locale: &str,
    #[case] back: &str,
    #[case] row: &str,
) {
    let mut harness = page_from_customer(locale, SIZE, 1);

    let button = harness.get_by_role_and_label(Role::Button, back).rect();
    assert!(button.bottom() <= harness.get_by_role(Role::Heading).rect().top());
    assert!(button.width() >= 44.0 && button.height() >= 44.0, "{button:?}");
    assert_eq!(painted_in(&harness, button), [format!("{CARET_LEFT} Anna Weber")]);
    assert!(sidebar_selected(&harness, row), "{row} is not selected");

    click(&mut harness, back);

    assert_eq!(harness.state().navigation().page(), Page::Customer(customer_id(1)));
}

#[test]
fn the_way_back_names_the_customer_the_user_came_from_not_the_bookings_customer() {
    let harness = page_from_customer("de", SIZE, 2);

    // Booking 1 is Anna's.
    assert!(harness.query_by_label("Zurück zu Bert Braun").is_some());
    assert!(harness.query_by_label("Zurück zu Anna Weber").is_none());
}

#[test]
fn a_customer_not_yet_known_leads_back_to_the_customers() {
    let mut harness = page_from_customer("de", SIZE, 9);

    let button = harness.get_by_role_and_label(Role::Button, "Zurück zu Kunden").rect();
    assert_eq!(painted_in(&harness, button), [format!("{CARET_LEFT} Kunden")]);

    click(&mut harness, "Zurück zu Kunden");

    assert_eq!(harness.state().navigation().page(), Page::Customers);
}

/// The width at which the title, the status, Edit and Delete do not fit one row.
const NARROW: egui::Vec2 = vec2(800.0, 500.0);

#[rstest]
#[case::narrow(NARROW)]
#[case::wide(SIZE)]
fn a_long_customer_name_is_cut_and_pushes_nothing_out(#[case] size: egui::Vec2) {
    let long = "W".repeat(oh3_core::MAX_NAME_CHARS);
    let (mut harness, worker) = app("de", size, two());
    worker.emit(StoreEvent::Customers(vec![
        customer(1, &long, "", ""),
        customer(2, "Bert Braun", "", ""),
    ]));
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    let back = format!("Zurück zu {long}");
    let button = harness.get_by_role_and_label(Role::Button, &back).rect();
    let edit = harness.get_by_role_and_label(Role::Button, "Bearbeiten").rect();
    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    assert!(button.width() >= 44.0 && button.height() >= 44.0, "{button:?}");
    // Delete is at the right edge of the page, in both layouts. (An uncut button's rect is clamped to the page too: the
    // wide case tells by the elided text below.)
    assert!(
        button.right() <= delete.right(),
        "{button:?} is wider than the page ({delete:?})"
    );
    if size == NARROW {
        // Edit and Delete share the row of the way back.
        assert!(button.right() < edit.left(), "{button:?} overlaps {edit:?}");
        // It takes the room Edit and Delete leave: the gap to Edit is the spacing between buttons (8) and a little.
        assert!(
            edit.left() - button.right() < 20.0,
            "{button:?} is cut short of {edit:?}"
        );
        assert!(delete.right() < size.x, "{delete:?} is cut off");
        assert!((button.center().y - edit.center().y).abs() < 1.0, "{button:?} {edit:?}");
    }
    let cut = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .any(|shape| match shape {
            egui::Shape::Text(text) => button.contains(text.pos) && text.galley.elided,
            _ => false,
        });
    assert!(cut, "the name is not cut");
}

#[test]
fn the_button_keeps_its_id_when_the_way_back_is_a_customer() {
    let button_id = |from: Page, label: &str| {
        let (mut harness, _worker) = app("de", SIZE, two());
        harness.state_mut().go(from);
        harness.state_mut().go(Page::Booking(booking_id(1)));
        harness.run();
        harness.get_by_role_and_label(Role::Button, label).accesskit_node().id()
    };

    let customer = button_id(Page::Customer(customer_id(1)), "Zurück zu Anna Weber");
    assert_eq!(customer, button_id(Page::Bookings, BACK));
    assert_eq!(customer, button_id(Page::Customer(customer_id(9)), "Zurück zu Kunden"));
}
