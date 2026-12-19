//! The payment filter: its dropdown, which rows it keeps, what an empty table says and what the page keeps of it.

use super::*;
use egui_phosphor::regular::CURRENCY_EUR;
use oh3_ui::test_support::{drag, shapes};

/// The five bookings with the first (Hochzeit) and the third (Porträts) paid.
fn some_paid() -> Vec<BookingSummary> {
    let mut list = bookings();
    list[0].booking.paid = true;
    list[2].booking.paid = true;
    list
}

/// Which of the five rows show, as they read unpaid or paid, top to bottom.
fn rows(harness: &Harness<'static, OH3App>) -> Vec<String> {
    let names: Vec<&str> = ALL.to_vec();
    let paid_names: Vec<String> = ALL.iter().map(|row| paid(row)).collect();
    let all: Vec<&str> = names.into_iter().chain(paid_names.iter().map(String::as_str)).collect();
    shown(harness, &all)
}

/// A row's name as it reads when the booking is paid.
fn paid(row: &str) -> String {
    row.replacen("Nicht bezahlt", "Bezahlt", 1)
}

/// The item `name` of the open list: the buttons of the list are marked as selected or not, the column title of the
/// same name is not.
fn item<'h>(harness: &'h Harness<'static, OH3App>, name: &'h str) -> egui_kittest::Node<'h> {
    let mut found = harness
        .query_all_by_role_and_label(Role::Button, name)
        .filter(|node| node.accesskit_node().toggled().is_some());
    let node = found.next().expect("no such item");
    assert!(found.next().is_none(), "two items");
    node
}

/// Opens the payment filter, the second dropdown of the page, and picks `name` in the list.
fn pick(harness: &mut Harness<'static, OH3App>, name: &str) {
    open_payment_filter(harness);
    item(harness, name).click();
    harness.run();
}

fn open_payment_filter(harness: &mut Harness<'static, OH3App>) {
    harness
        .query_all_by_role(Role::ComboBox)
        .nth(1)
        .expect("the payment filter")
        .click();
    harness.run();
}

#[test]
fn the_filter_starts_on_any_payment_right_after_the_status_filter_and_as_wide_as_it() {
    let (harness, _worker) = page();

    assert_eq!(combos(&harness), [FOUR, ANY]);
    let status = harness.get_by_role_and_label(Role::ComboBox, FOUR).rect();
    let payment = harness.get_by_role_and_label(Role::ComboBox, ANY).rect();
    assert!(status.right() <= payment.left(), "{status:?} {payment:?}");
    assert_eq!(payment.width(), status.width());
    assert!(
        (payment.top() - status.top()).abs() < 1.0,
        "in one row: {status:?} {payment:?}"
    );
}

#[test]
fn paid_lists_the_paid_bookings_only_and_the_button_shows_the_euro_icon_and_the_name() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    click(&mut harness, "Alle");
    assert_eq!(rows(&harness).len(), 4, "setup: all but the cancelled");

    pick(&mut harness, "Bezahlt");

    assert_eq!(rows(&harness), [paid(PORTRAETS), paid(HOCHZEIT)]);
    assert_eq!(combos(&harness), [FOUR, "Zahlung: Bezahlt"]);
    let button = harness.get_by_role_and_label(Role::ComboBox, "Zahlung: Bezahlt").rect();
    let euro = shapes(&harness)
        .into_iter()
        .filter(|shape| {
            matches!(shape, egui::Shape::Text(t) if t.galley.text().contains(CURRENCY_EUR)
            && button.contains_rect(t.visual_bounding_rect()))
        })
        .count();
    assert_eq!(euro, 1, "the icon in the button");
}

#[test]
fn unpaid_lists_the_unpaid_bookings_only() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    click(&mut harness, "Alle");

    pick(&mut harness, "Offen");

    assert_eq!(rows(&harness), [ANGEFRAGT, WEIHNACHT]);
    assert_eq!(combos(&harness), [FOUR, "Zahlung: Offen"]);
}

#[test]
fn any_payment_lists_them_all_again() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    pick(&mut harness, "Offen");
    assert_eq!(rows(&harness), [ANGEFRAGT, WEIHNACHT], "setup");

    pick(&mut harness, "Alle Zahlungen");

    assert_eq!(rows(&harness).len(), 3);
    assert_eq!(combos(&harness), [FOUR, ANY]);
}

#[test]
fn the_payment_combines_with_the_status_filter() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    click(&mut harness, "Alle");
    pick(&mut harness, "Bezahlt");
    toggle_status(&mut harness, "Abgeschlossen");

    assert_eq!(rows(&harness), [paid(HOCHZEIT)]);
}

#[test]
fn the_payment_filter_is_named_in_english_in_english() {
    let (mut harness, _worker) = page_at("en", WIDE, some_paid());
    assert_eq!(combos(&harness)[1], "Payment: Any payment");

    open_payment_filter(&mut harness);
    for name in ["Any payment", "Paid", "Unpaid"] {
        item(&harness, name);
    }
    item(&harness, "Unpaid").click();
    harness.run();

    assert_eq!(combos(&harness)[1], "Payment: Unpaid");
}

#[test]
fn a_payment_with_no_matching_booking_says_no_matches() {
    let (mut harness, _worker) = page();
    assert!(!has_text(&harness, "Keine Treffer"), "setup");

    pick(&mut harness, "Bezahlt");

    assert_eq!(rows(&harness), Vec::<String>::new());
    assert!(has_text(&harness, "Keine Treffer"));
    assert!(!has_text(&harness, "Keine anstehenden Buchungen"));
}

#[test]
fn no_status_is_still_said_before_a_payment_filter_says_no_matches() {
    let (mut harness, _worker) = page();
    pick(&mut harness, "Bezahlt");
    for status in ["Angefragt", "Bestätigt", "Nachbearbeitung", "Abgeschlossen"] {
        toggle_status(&mut harness, status);
    }

    assert!(has_text(&harness, "Kein Status gewählt"));
    assert!(!has_text(&harness, "Keine Treffer"));
}

#[test]
fn the_payment_survives_a_visit_to_another_page_not_a_restart() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    pick(&mut harness, "Bezahlt");
    assert_eq!(rows(&harness), [paid(HOCHZEIT)], "setup");

    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "Buchungen");

    assert_eq!(combos(&harness), [FOUR, "Zahlung: Bezahlt"]);
    assert_eq!(rows(&harness), [paid(HOCHZEIT)]);
}

#[test]
fn a_new_payment_is_worked_out_once_and_the_same_one_again_is_not() {
    let (mut harness, _worker) = page_at("de", WIDE, some_paid());
    let before = harness.state().bookings_state().computed();

    pick(&mut harness, "Bezahlt");
    assert_eq!(harness.state().bookings_state().computed(), before + 1, "a payment");
    harness.run();
    assert_eq!(harness.state().bookings_state().computed(), before + 1, "a frame later");
}

/// In the row of the first booking, right of the open list and left of the row's icons.
fn in_the_first_row(harness: &Harness<'static, OH3App>) -> egui::Pos2 {
    let row = content_buttons(harness, HOCHZEIT)[0].rect();
    egui::pos2(row.right() - 12.0, row.center().y)
}

fn on_its_trash(harness: &Harness<'static, OH3App>) -> egui::Pos2 {
    let trash = "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 löschen";
    content_buttons(harness, trash)[0].rect().center()
}

fn on_a_title(harness: &Harness<'static, OH3App>) -> egui::Pos2 {
    content_buttons(harness, "Titel")[0].rect().center()
}

/// What a click in the table can do: open a page, open a dialog, sort.
fn outcome(harness: &mut Harness<'static, OH3App>) -> (String, bool, Vec<String>) {
    let dialog = harness.state_mut().dialogs_mut().is_open();
    (heading(harness), dialog, rows(harness))
}

#[rstest::rstest]
#[case::a_row(in_the_first_row)]
#[case::a_rows_icon(on_its_trash)]
#[case::a_title(on_a_title)]
fn a_click_beside_the_open_payment_filter_closes_it_and_is_none_on_the_table(
    #[case] place: fn(&Harness<'static, OH3App>) -> egui::Pos2,
) {
    let (mut harness, _worker) = page();
    let at = place(&harness);
    let before = outcome(&mut harness);
    open_payment_filter(&mut harness);
    let list = item(&harness, "Offen").rect();
    assert!(!list.contains(at), "setup: {list:?} covers {at:?}");

    drag(&mut harness, at, at);
    assert!(
        harness.query_all_by_role_and_label(Role::Button, "Offen").count() == 0,
        "the list is still open"
    );
    assert_eq!(outcome(&mut harness), before);

    // The next one is.
    drag(&mut harness, at, at);
    assert_ne!(outcome(&mut harness), before);
}

#[test]
fn a_changed_payment_scrolls_the_table_to_the_top() {
    let list: Vec<BookingSummary> = (0..200u128)
        .map(|i| {
            let day = date(2026, 12, 16).saturating_add(jiff::Span::new().days(i64::try_from(i).unwrap()));
            let mut booking = booked(i + 1, 1, day, Confirmed, &format!("Buchung {i:04}"), "");
            booking.booking.paid = i % 2 == 1;
            booking
        })
        .collect();
    let (mut harness, _worker) = page_at("de", WIDE, list);
    harness.hover_at(egui::pos2(700.0, 500.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, -3000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30); // the scroll animates
    assert!(
        harness.query_by_label_contains("Buchung 0000").is_none(),
        "setup: scrolled down"
    );

    pick(&mut harness, "Offen");

    harness.get_by_label_contains("Buchung 0000");
}
