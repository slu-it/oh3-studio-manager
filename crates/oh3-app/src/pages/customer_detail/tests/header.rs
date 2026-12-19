//! The way to a customer's page and back, its title and its actions.

use super::*;
use crate::test_support::{click_sidebar, sidebar_button};
use egui::accesskit::Toggled;
use rstest::rstest;

#[test]
fn the_title_is_the_customers_name_and_the_sidebar_stays_on_customers() {
    let (harness, _worker) = anna();

    assert_eq!(heading(&harness), "Anna Weber");
    let row = sidebar_button(&harness, "Kunden").accesskit_node().toggled();
    assert_eq!(row, Some(Toggled::True));
}

#[rstest]
#[case::german("de", "Zurück zu Kunden", "Kunden")]
#[case::english("en", "Back to Customers", "Customers")]
fn the_button_above_the_title_leads_back_to_the_table(#[case] locale: &str, #[case] back: &str, #[case] table: &str) {
    let (mut harness, _worker) = page_at(locale, SIZE, 1, people(), vec![]);
    let button = harness.get_by_role_and_label(Role::Button, back).rect();
    assert!(button.bottom() <= harness.get_by_role(Role::Heading).rect().top());
    assert!(button.width() >= 44.0 && button.height() >= 44.0, "{button:?}");

    click(&mut harness, back);

    assert_eq!(heading(&harness), table);
}

#[test]
fn a_customer_deleted_while_the_page_is_open_opens_the_customers_page() {
    let (mut harness, worker) = anna();
    let mut people = people();
    people[0].archived = true;

    worker.emit(StoreEvent::Customers(people));
    harness.run();

    assert_eq!(heading(&harness), "Kunden");
}

#[test]
fn the_sidebars_customers_row_leads_to_the_table_from_the_page() {
    let (mut harness, _worker) = anna();

    click_sidebar(&mut harness, "Kunden");

    assert_eq!(heading(&harness), "Kunden");
}

#[test]
fn new_booking_opens_the_booking_sheet_for_this_customer_on_today() {
    let (mut harness, worker) = anna();

    click(&mut harness, "Neue Buchung");

    harness.get_by_role_and_label(Role::Button, "Kunde, Anna Weber");
    click(&mut harness, "Speichern");
    let commands = commands(&worker);
    let [StoreCommand::SaveBooking { editing, booking, .. }] = commands.as_slice() else {
        panic!("expected one save");
    };
    assert_eq!(*editing, None);
    assert_eq!((booking.customer, booking.day), (customer_id(1), date(2026, 12, 16)));
}

/// The booking the worker names in its answer to the save.
const NEW: oh3_core::BookingId = oh3_core::BookingId(uuid::Uuid::from_u128(20));

/// Opens the sheet for a new booking by the button, saves it as attempt 1 and has the worker answer Ok with `NEW`.
fn save_new_booking(harness: &mut Harness<'static, OH3App>, worker: &FakeWorker) {
    click(harness, "Neue Buchung");
    click(harness, "Speichern");
    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_some(),
        "setup: the save waits"
    );
    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::store::SavedId::Booking(NEW)),
    ));
    harness.run();
}

#[test]
fn a_new_booking_saved_opens_its_page_with_the_customer_as_the_way_back() {
    let (mut harness, worker) = anna();

    save_new_booking(&mut harness, &worker);

    assert_eq!(harness.state().navigation().page(), Page::Booking(NEW));
    let row = sidebar_button(&harness, "Kunden").accesskit_node().toggled();
    assert_eq!(row, Some(Toggled::True));
    click(&mut harness, "Zurück zu Anna Weber");
    assert_eq!(harness.state().navigation().page(), Page::Customer(customer_id(1)));
    assert_eq!(heading(&harness), "Anna Weber");
}

#[test]
fn edit_opens_the_customers_sheet() {
    let (mut harness, _worker) = anna();

    click(&mut harness, "Bearbeiten");

    assert!(has_text(&harness, "Kunde bearbeiten"));
    let name = harness.get_by_role_and_label(Role::TextInput, "Name").value();
    assert_eq!(name.as_deref(), Some("Anna Weber"));
}

#[test]
fn delete_asks_what_the_customer_still_has_before_it_deletes() {
    let (mut harness, worker) = anna();

    click(&mut harness, "Löschen");

    assert!(has_text(&harness, "Kunde löschen?"));
    assert_eq!(
        commands(&worker),
        [StoreCommand::CheckCustomer(customer_id(1), date(2026, 12, 16))]
    );
}

/// Where the buttons are.
#[derive(Debug, Clone, Copy)]
enum Row {
    BesideTitle,
    WithBack,
    UnderName,
}

#[rstest]
#[case::wide(SIZE, Row::BesideTitle)]
// The title needs 200 points and the buttons 440 in German; the page is 344 points narrower than the window.
#[case::just_wide_enough(vec2(1000.0, 600.0), Row::BesideTitle)]
#[case::just_too_narrow(vec2(960.0, 600.0), Row::WithBack)]
#[case::too_narrow_for_the_back_button_as_well(SMALL, Row::UnderName)]
fn the_buttons_are_beside_the_title_in_the_row_of_the_way_back_or_under_the_name(
    #[case] size: egui::Vec2,
    #[case] row: Row,
) {
    let (harness, _worker) = page_at("de", size, 1, people(), vec![]);

    let title = harness.get_by_role(Role::Heading).rect();
    let back = button(&harness, "Zurück zu Kunden");
    let names = ["Neue Buchung", "Bearbeiten", "Löschen"];
    let rects: Vec<Rect> = names.iter().map(|name| button(&harness, name)).collect();
    for (name, rect) in names.iter().zip(&rects) {
        match row {
            Row::BesideTitle => assert!(
                (rect.center().y - title.center().y).abs() < 30.0,
                "{name} {rect:?} {title:?}"
            ),
            Row::WithBack => assert!(
                (rect.center().y - back.center().y).abs() < 1.0,
                "{name} {rect:?} {back:?}"
            ),
            Row::UnderName => assert!(rect.top() >= title.bottom(), "{name} {rect:?} {title:?}"),
        }
        assert!(rect.right() <= size.x - 32.0 + 0.5, "{name} {rect:?}");
    }
    assert!(
        rects[0].right() < rects[1].left() && rects[1].right() < rects[2].left(),
        "{rects:?}"
    );
    match row {
        Row::UnderName => assert!(
            (rects[0].left() - title.left()).abs() < 1.0,
            "the buttons start under the name: {rects:?} {title:?}"
        ),
        _ => assert!(
            rects[2].right() > size.x - 60.0,
            "the buttons end at the right edge: {rects:?}"
        ),
    }
}

#[test]
fn in_the_smallest_window_the_name_comes_before_the_buttons_and_their_text_is_centred() {
    let (harness, _worker) = page_at("de", SMALL, 1, people(), vec![]);

    let back = button(&harness, "Zurück zu Kunden");
    let title = harness.get_by_role(Role::Heading).rect();
    assert!(back.bottom() <= title.top(), "{back:?} {title:?}");
    for (name, text) in [
        ("Neue Buchung", "Neue Buchung"),
        ("Bearbeiten", "Bearbeiten"),
        ("Löschen", "Löschen"),
    ] {
        let rect = button(&harness, name);
        assert!(rect.top() >= title.bottom(), "{name} {rect:?} {title:?}");
        let painted = oh3_ui::test_support::shapes(&harness)
            .into_iter()
            .find_map(|shape| match shape {
                egui::Shape::Text(shape) if shape.galley.text().ends_with(text) => Some(shape.visual_bounding_rect()),
                _ => None,
            })
            .unwrap();
        assert!(
            (painted.center().y - rect.center().y).abs() <= 2.0,
            "{name}: the text is at {painted:?} in {rect:?}"
        );
    }
}

#[test]
fn in_the_smallest_window_tab_goes_from_the_way_back_over_the_buttons_in_the_order_they_are_seen() {
    let (mut harness, _worker) = page_at("de", SMALL, 1, people(), vec![]);
    let mut seen = Vec::new();
    for _ in 0..14 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(5);
        #[allow(clippy::redundant_closure_for_method_calls)]
        let node = harness.query_by(|node| node.is_focused());
        if let Some(name) = node.and_then(|node| node.accesskit_node().label()) {
            seen.push(name.clone());
        }
    }
    let wanted = ["Zurück zu Kunden", "Neue Buchung", "Bearbeiten", "Löschen"];
    let order: Vec<&str> = seen
        .iter()
        .map(String::as_str)
        .filter(|name| wanted.contains(name))
        .take(4)
        .collect();
    assert_eq!(order, wanted, "{seen:?}");
}

#[test]
fn no_control_reaches_under_the_pages_own_bar() {
    let (harness, _worker) = page_at("de", SMALL, 1, people(), vec![]);
    // The page ends 34 points left of the window; its solid bar lies inside that.
    let free = SMALL.x - 34.0 - egui::style::ScrollStyle::solid().bar_width;

    for name in [
        "Löschen",
        "Bearbeiten",
        "Neue Buchung",
        "E-Mail kopieren",
        "Telefon kopieren",
    ] {
        let rect = button(&harness, name);
        assert!(
            rect.right() <= free + 0.5,
            "{name} {rect:?} reaches under the bar at {free}"
        );
    }
}
