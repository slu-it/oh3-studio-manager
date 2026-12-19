//! The booking's data under the title: customer, day and people in a row, and the note.

use super::*;
use oh3_ui::style::BODY;

const DAY: &str = "Freitag, 18. Dezember 2026";

#[rstest]
#[case::german("de", "Freitag, 18. Dezember 2026", "4 Personen")]
#[case::english("en", "Friday 18 December 2026", "4 people")]
fn customer_day_and_people_stand_in_a_row_under_the_title(
    #[case] locale: &str,
    #[case] day: &str,
    #[case] people: &str,
) {
    let (harness, _worker) = page_at(locale, SIZE, hochzeit());

    let customer = harness.get_by_role_and_label(Role::Link, "Anna Weber").rect();
    let (day, people) = (rect(&harness, day), rect(&harness, people));
    assert!(harness.get_by_role(Role::Heading).rect().bottom() <= customer.top());
    assert!(
        customer.right() < day.left() && day.right() < people.left(),
        "{customer:?} {day:?} {people:?}"
    );
    for rect in [day, people] {
        assert!(
            (rect.center().y - customer.center().y).abs() < 1.0,
            "{rect:?} {customer:?}"
        );
    }
    assert!(customer.width() >= 44.0 && customer.height() >= 44.0, "{customer:?}");
}

#[test]
fn without_people_or_a_note_nothing_stands_for_them() {
    let (harness, _worker) = page_at("de", SIZE, booked(1, 1, FRIDAY, Confirmed, "Hochzeit", ""));

    assert!(has_text(&harness, DAY));
    assert!(harness.query_by_label_contains("Person").is_none());
    assert_eq!(harness.query_all_by_label("").count(), 0);
}

#[test]
fn the_customer_leads_to_their_page_and_the_sidebar_goes_to_the_customers() {
    let (mut harness, _worker) = page_at("de", SIZE, hochzeit());

    harness.get_by_role_and_label(Role::Link, "Anna Weber").click();
    harness.run();

    assert_eq!(heading(&harness), "Anna Weber");
    assert!(!has_text(&harness, "Kunde bearbeiten"), "a sheet opened");
    let row = sidebar_button(&harness, "Kunden").accesskit_node().toggled();
    assert_eq!(row, Some(Toggled::True));
}

#[rstest]
#[case::deleted(3, "Dora Gone (gelöscht)")]
#[case::still_to_come(9, "–")]
fn a_customer_without_a_sheet_is_plain_text(#[case] customer: u128, #[case] name: &str) {
    let (harness, _worker) = page_at("de", SIZE, booked(1, customer, FRIDAY, Confirmed, "Hochzeit", ""));

    assert!(has_text(&harness, name));
    assert!(harness.query_by_role(Role::Link).is_none());
}

#[test]
fn the_row_wraps_and_a_long_name_is_cut_to_it() {
    let (mut harness, worker) = page_at("de", vec2(800.0, 500.0), hochzeit());
    let name = "Veranstaltungsgesellschaft für Hochzeiten und andere große Feste am See mbH & Co. KG, München";
    worker.emit(StoreEvent::Customers(vec![customer(1, name, "", "")]));
    harness.run();

    let customer = harness.get_by_role_and_label(Role::Link, name).rect();
    let day = rect(&harness, DAY);
    assert!(customer.right() <= 800.0 - 24.0, "{customer:?}");
    assert!(customer.height() < 45.0, "{customer:?}");
    assert!(
        day.top() >= customer.bottom() && (day.left() - customer.left()).abs() < 0.5,
        "{day:?} {customer:?}"
    );
}

#[test]
fn a_short_note_is_as_tall_as_its_lines() {
    let (harness, _worker) = page_at("de", SIZE, with_note(hochzeit(), "Nebelmaschine\nund Torte"));

    let note = rect(&harness, "Nebelmaschine\nund Torte");
    assert!(note.top() >= rect(&harness, DAY).bottom(), "{note:?}");
    assert!((2.0 * BODY..3.0 * BODY).contains(&note.height()), "{note:?}");
    let zoom = harness.get_by_role_and_label(Role::Button, "Vergrößern").rect();
    assert!(zoom.top() - note.bottom() < 100.0, "{note:?} {zoom:?}");
}

#[test]
fn of_a_long_note_three_lines_show_and_the_rest_scrolls() {
    let three = with_note(hochzeit(), "Zeile 1\nZeile 2\nZeile 3");
    let zoom =
        |harness: &Harness<'static, OH3App>| harness.get_by_role_and_label(Role::Button, "Vergrößern").rect().top();
    let expected = zoom(&page_at("de", SIZE, three).0);
    let one = zoom(&page_at("de", SIZE, with_note(hochzeit(), "Zeile 1")).0);
    let row = (expected - one) / 2.0;
    assert!(
        (BODY..1.5 * BODY).contains(&row),
        "three lines are {expected} down, one {one}"
    );
    let lines: Vec<String> = (1..=12).map(|n| format!("Zeile {n}")).collect();
    let note = lines.join("\n");
    let (mut harness, _worker) = page_at("de", SIZE, with_note(hochzeit(), &note));
    assert!((zoom(&harness) - expected).abs() < 1.0, "{} {expected}", zoom(&harness));

    let text = rect(&harness, &note);
    let at = egui::pos2(text.left() + 20.0, rect(&harness, DAY).bottom() + 30.0);
    wheel(&mut harness, at, 60.0);

    let moved = text.top() - rect(&harness, &note).top();
    assert!((moved - 60.0).abs() < 1.0, "scrolled by {moved}");
}

/// What was scrolled before the page of the booking opened.
#[derive(Debug, Clone, Copy)]
enum Before {
    ItsCustomersNotes,
    AnotherBookingsNote,
}

#[rstest]
#[case::the_notes_of_its_customer(Before::ItsCustomersNotes)]
#[case::the_note_of_another_booking(Before::AnotherBookingsNote)]
fn a_note_starts_at_its_top_after_the_one_of_another_record_was_scrolled(#[case] before: Before) {
    let lines: Vec<String> = (1..=12).map(|n| format!("Zeile {n}")).collect();
    let note = lines.join("\n");
    let booking = |n, title| with_note(booked(n, 1, FRIDAY, Confirmed, title, ""), &note);
    let mut anna = customer(1, "Anna Weber", "", "");
    let raw = RawCustomer {
        name: "Anna Weber".to_owned(),
        notes: note.clone(),
        ..RawCustomer::default()
    };
    anna.details = CustomerDetails::parse(&raw).unwrap();
    let showing = |page| {
        let (mut harness, worker) = app("de", SIZE, vec![booking(1, "Hochzeit"), booking(2, "Taufe")]);
        worker.emit(StoreEvent::Customers(vec![anna.clone()]));
        harness.state_mut().go(page);
        harness.run();
        (harness, worker)
    };
    let expected = rect(&showing(Page::Booking(booking_id(1))).0, &note);
    let (mut harness, _worker) = showing(match before {
        Before::ItsCustomersNotes => Page::Customer(anna.id),
        Before::AnotherBookingsNote => Page::Booking(booking_id(2)),
    });
    let shown = rect(&harness, &note);
    wheel(&mut harness, shown.left_top() + vec2(20.0, 30.0), 2000.0);
    assert!(rect(&harness, &note).top() < shown.top() - 100.0, "setup: not scrolled");

    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    assert_eq!(rect(&harness, &note), expected);
}
