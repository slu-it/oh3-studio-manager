//! The two segments over the table, the bookings and the entries.

use super::*;
use crate::test_support::{flip_chips, shown_studios};
use egui::accesskit::Toggled;
use oh3_core::CalendarMode;
use oh3_ui::test_support::with_entry;
use rstest::rstest;

/// Anna's bookings 1 (18 December, "Hochzeit", 4 people, an entry), 2 (2 December, requested, "Porträts") and 3 (10 January,
/// "Neujahr"), and Bert's 4.
fn bookings() -> Vec<BookingSummary> {
    vec![
        with_entry(booked(1, 1, date(2026, 12, 18), Confirmed, "Hochzeit", "4"), 1, 10, 12),
        booked(
            2,
            1,
            date(2026, 12, 2),
            oh3_core::BookingStatus::Requested,
            "Porträts",
            "",
        ),
        booked(3, 1, date(2027, 1, 10), Confirmed, "Neujahr", ""),
        booked(4, 2, date(2026, 12, 20), Confirmed, "Berts", ""),
    ]
}

/// Entry `n` of Anna on `day` from `from` to `to` o'clock in studio `studio`, titled `title`, with the type `kind`.
pub(super) fn entry(
    n: u128,
    day: Date,
    (from, to): (&str, &str),
    studio: u128,
    title: &str,
    kind: Option<u128>,
) -> CalendarEntry {
    let at = |text| oh3_core::at(day, quarter(text));
    CalendarEntry {
        id: entry_id(n),
        studio: id(studio),
        kind: kind.map(type_id),
        time: TimeRange::new(at(from), at(to)).unwrap(),
        link: EntryLink::Standalone(Some(customer_id(1))),
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

/// Anna's entries as the worker sends them, by start: "Beratung" on 1 December and "Probe" on 17 December.
pub(super) fn entries() -> Vec<CalendarEntry> {
    vec![
        entry(1, date(2026, 12, 1), ("14:00", "15:00"), 2, "Beratung", None),
        entry(2, date(2026, 12, 17), ("10:00", "11:00"), 1, "Probe", Some(1)),
    ]
}

/// Anna's page with her bookings and entries, in `locale`.
pub(super) fn showing(locale: &str, size: egui::Vec2) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = page_at(locale, size, 1, people(), bookings());
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), entries()));
    harness.run();
    (harness, worker)
}

/// The names of the buttons that are rows of a table, top to bottom: those that start with a weekday and a date, or, for
/// the entries' table, with a date.
pub(super) fn rows(harness: &Harness<'static, OH3App>, marker: &str) -> Vec<String> {
    let mut found: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| Some((node.rect().top(), node.accesskit_node().label()?)))
        .filter(|(_, name)| name.contains(marker))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name)| name).collect()
}

/// The segment named `label`: not a column title of the same name.
fn segment<'h>(harness: &'h Harness<'static, OH3App>, label: &'h str) -> egui_kittest::Node<'h> {
    let mut found = harness
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.accesskit_node().toggled().is_some());
    let node = found.next().expect("no such segment");
    assert!(found.next().is_none(), "two segments");
    node
}

/// Whether a column title of `role` is `title`, as it reads or with its direction after a comma.
pub(super) fn has_title(harness: &Harness<'static, OH3App>, role: Role, title: &str) -> bool {
    harness.query_all_by_role(role).any(|node| {
        let name = node.accesskit_node().label().unwrap_or_default();
        name == title || name.starts_with(&format!("{title}, "))
    })
}

/// Whether a text equal to `title` is painted: a title that cannot be clicked is no node of the accessibility tree.
pub(super) fn painted(harness: &Harness<'static, OH3App>, title: &str) -> bool {
    oh3_ui::test_support::shapes(harness)
        .into_iter()
        .any(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == title))
}

pub(super) fn selected(harness: &Harness<'static, OH3App>, label: &str) -> Option<Toggled> {
    harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .toggled()
}

#[rstest]
#[case::german("de", "Buchungen (3)", "Kalendereinträge (2)")]
#[case::english("en", "Bookings (3)", "Calendar entries (2)")]
fn the_segments_count_the_customers_bookings_and_entries_and_bookings_come_first(
    #[case] locale: &str,
    #[case] bookings: &str,
    #[case] entries: &str,
) {
    let (harness, _worker) = showing(locale, SIZE);

    assert_eq!(selected(&harness, bookings), Some(Toggled::True));
    assert_eq!(selected(&harness, entries), Some(Toggled::False));
    let (control, header) = (button(&harness, bookings), harness.get_by_role(Role::Heading).rect());
    assert!(
        control.top() > header.bottom() && control.height() >= 44.0,
        "{control:?}"
    );
}

#[test]
fn the_bookings_table_lists_this_customers_bookings_newest_day_first() {
    let (harness, _worker) = showing("de", SIZE);

    let names = rows(&harness, "Hochzeit")
        .into_iter()
        .chain(rows(&harness, "Porträts"))
        .chain(rows(&harness, "Neujahr"))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Bestätigt, Nicht bezahlt, Fr., 18.12.2026, Hochzeit, 4, A 10:00–12:00",
            "Angefragt, Nicht bezahlt, Mi., 2.12.2026, Porträts, Noch keine Kalendereinträge",
            "Bestätigt, Nicht bezahlt, So., 10.1.2027, Neujahr, Noch keine Kalendereinträge",
        ]
    );
    let order = |label: &str| harness.get_by_label_contains(label).rect().top();
    assert!(order("Neujahr") < order("Hochzeit") && order("Hochzeit") < order("Porträts"));
    assert!(!has_text(&harness, "Berts") && harness.query_by_label_contains("Berts").is_none());
}

#[test]
fn a_cancelled_booking_of_the_customer_is_in_their_bookings_table_too() {
    let mut list = bookings();
    list[1].booking.status = oh3_core::BookingStatus::Cancelled;
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), list);
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), entries()));
    harness.run();

    assert_eq!(
        rows(&harness, "Porträts"),
        ["Storniert, Nicht bezahlt, Mi., 2.12.2026, Porträts, Noch keine Kalendereinträge"]
    );
}

#[test]
fn the_bookings_table_has_the_bookings_pages_columns_without_the_customer() {
    let (harness, _worker) = showing("de", SIZE);

    for title in ["Status", "Bezahlt", "Datum", "Titel", "Personen", "Kalendereinträge"] {
        assert!(has_title(&harness, Role::Button, title), "{title}");
    }
    assert!(!has_title(&harness, Role::Button, "Kunde"));
    assert!(!painted(&harness, "Kunde"));
}

#[test]
fn the_customers_page_has_no_payment_filter() {
    let (harness, _worker) = showing("de", SIZE);

    assert_eq!(harness.query_all_by_role(Role::ComboBox).count(), 0);
}

#[test]
fn in_the_smallest_window_the_title_is_the_last_share_column_to_go() {
    let (harness, _worker) = showing("de", SMALL);

    for title in ["Status", "Datum", "Titel"] {
        assert!(has_title(&harness, Role::Button, title), "{title}");
    }
    assert!(!has_title(&harness, Role::Button, "Personen"));
}

#[test]
fn a_click_on_a_booking_opens_its_page_and_the_pencil_and_the_trash_work_as_on_the_bookings_page() {
    let (mut harness, _worker) = showing("de", SIZE);
    let day = "Freitag, 18. Dezember 2026";

    click(&mut harness, &format!("Buchung von Anna Weber am {day} bearbeiten"));
    assert!(has_text(&harness, "Buchung bearbeiten"));
    click(&mut harness, "Abbrechen");
    click(&mut harness, &format!("Buchung von Anna Weber am {day} löschen"));
    assert!(has_text(&harness, "Buchung löschen?"));
    click(&mut harness, "Abbrechen");
    harness.get_by_label_contains("Hochzeit, 4").click();
    harness.run();

    assert_eq!(heading(&harness), "Hochzeit");
}

#[test]
fn a_customer_without_bookings_says_so_and_the_segment_says_0() {
    let (harness, _worker) = page_at("de", SIZE, 2, people(), vec![]);

    assert_eq!(selected(&harness, "Buchungen (0)"), Some(Toggled::True));
    harness.get_by_label("Noch keine Buchungen");
}

#[test]
fn the_entries_table_lists_the_standalone_entries_newest_first_without_pencil_and_trash() {
    let (mut harness, _worker) = showing("de", SIZE);

    click(&mut harness, "Kalendereinträge (2)");

    assert_eq!(selected(&harness, "Kalendereinträge (2)"), Some(Toggled::True));
    assert_eq!(
        rows(&harness, "2026"),
        [
            "Do., 17.12.2026 10:00–11:00, A, Event, Probe",
            "Di., 1.12.2026 14:00–15:00, B, Beratung",
        ]
    );
    for title in ["Datum & Uhrzeit", "Studio", "Eintragsart", "Titel"] {
        assert!(painted(&harness, title), "{title}");
    }
    assert!(harness.query_all_by_label_contains("bearbeiten").next().is_none());
    assert!(harness.query_all_by_label_contains("löschen").next().is_none());
    assert!(
        harness.query_by_label_contains("Hochzeit").is_none(),
        "the bookings table is still there"
    );
}

#[test]
fn a_click_on_an_entry_opens_the_overviews_day_with_its_sheet() {
    let (mut harness, _worker) = showing("de", SIZE);
    click(&mut harness, "Kalendereinträge (2)");

    harness.get_by_label_contains("Probe").click();
    harness.run();

    assert_eq!(heading(&harness), "Übersicht");
    assert!(has_text(&harness, "Kalendereintrag bearbeiten"));
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").value();
    assert_eq!(title.as_deref(), Some("Probe"));
    let calendar = harness.state().calendar();
    assert_eq!(
        (calendar.date(), calendar.mode()),
        (date(2026, 12, 17), CalendarMode::Day)
    );
}

// "Probe" is in studio A.
#[rstest]
#[case::its_studio_was_hidden(&["A", "B"], &["A"])]
#[case::only_another_was(&["B"], &["A"])]
fn a_click_on_an_entry_shows_its_studio_in_the_overview_again_and_no_other(
    #[case] hidden: &[&str],
    #[case] shown: &[&str],
) {
    let (mut harness, worker) = app("de", SIZE, people(), bookings());
    flip_chips(&mut harness, hidden);
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), entries()));
    harness.run();
    click(&mut harness, "Kalendereinträge (2)");

    harness.get_by_label_contains("Probe").click();
    harness.run();

    assert_eq!(heading(&harness), "Übersicht");
    assert_eq!(shown_studios(&harness), shown);
}

#[test]
fn a_customer_without_entries_says_so() {
    let (mut harness, worker) = page_at("de", SIZE, 2, people(), vec![]);
    worker.emit(StoreEvent::CustomerEntries(customer_id(2), vec![]));
    harness.run();

    assert_eq!(selected(&harness, "Kalendereinträge (0)"), Some(Toggled::False));
    click(&mut harness, "Kalendereinträge (0)");

    harness.get_by_label("Noch keine Kalendereinträge");
}

#[rstest]
#[case::not_answered_yet(None)]
#[case::the_answer_of_another_customer(Some(2))]
fn while_the_entries_are_not_known_the_segment_has_no_number_and_the_table_says_so(#[case] answered: Option<u128>) {
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), bookings());
    if let Some(other) = answered {
        worker.emit(StoreEvent::CustomerEntries(customer_id(other), entries()));
        harness.run();
    }

    segment(&harness, "Kalendereinträge").click();
    harness.run();

    harness.get_by_label("Die Kalendereinträge sind noch nicht geladen");
    assert!(
        harness.query_by_label("Noch keine Kalendereinträge").is_none(),
        "none is not said before the answer"
    );
    assert!(harness.query_by_label_contains("Probe").is_none());
}

#[test]
fn the_entries_of_the_customer_shown_before_are_not_the_next_ones() {
    let (mut harness, worker) = showing("de", SIZE);

    // Straight from one page to the other: the frame that opens it still has the entries of the first, the watch is
    // changed after the page is drawn.
    harness.state_mut().go(Page::Customer(customer_id(2)));
    harness.step();
    segment(&harness, "Kalendereinträge");
    harness.run();
    worker.commands();

    segment(&harness, "Kalendereinträge").click();
    harness.run();
    harness.get_by_label("Die Kalendereinträge sind noch nicht geladen");
    assert!(harness.query_by_label_contains("Probe").is_none());
}

/// Anna's page with her entries and entry 3, part of her booking 1 ("Hochzeit") without a title of its own, on
/// 18 December from 10:00 to 12:00 in studio B.
fn showing_with_a_booking_entry(locale: &str) -> (Harness<'static, OH3App>, FakeWorker) {
    showing_with_a_booking_entry_titled(locale, "")
}

/// [`showing_with_a_booking_entry`] with the entry titled `title`.
fn showing_with_a_booking_entry_titled(locale: &str, title: &str) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = page_at(locale, SIZE, 1, people(), bookings());
    let mut booked = entry(3, date(2026, 12, 18), ("10:00", "12:00"), 2, title, None);
    booked.link = EntryLink::Booking(oh3_core::BookingId(uuid::Uuid::from_u128(1)));
    let mut all = entries();
    all.push(booked);
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), all));
    harness.run();
    click(
        &mut harness,
        if locale == "de" {
            "Kalendereinträge (3)"
        } else {
            "Calendar entries (3)"
        },
    );
    (harness, worker)
}

#[test]
fn a_booking_entry_shows_its_bookings_status_icon_and_title_and_a_standalone_one_nothing() {
    let (harness, _worker) = showing_with_a_booking_entry("de");

    assert_eq!(
        rows(&harness, "2026"),
        [
            "Bestätigt, Fr., 18.12.2026 10:00–12:00, B, Hochzeit",
            "Do., 17.12.2026 10:00–11:00, A, Event, Probe",
            "Di., 1.12.2026 14:00–15:00, B, Beratung",
        ]
    );
    assert!(has_title(&harness, Role::Button, "Status"));
    assert!(
        painted(&harness, oh3_ui::booking_status::glyph(Confirmed)),
        "the icon of the booking's status"
    );
}

#[test]
fn the_status_icon_of_a_booking_entry_is_named_in_the_language() {
    let (harness, _worker) = showing_with_a_booking_entry("en");

    assert_eq!(
        rows(&harness, "2026")[0],
        "Confirmed, Fri 18 Dec 2026 10:00–12:00, B, Hochzeit"
    );
}

#[test]
fn a_click_on_a_booking_entry_opens_the_overviews_day_with_its_sheet() {
    let (mut harness, _worker) = showing_with_a_booking_entry("de");

    harness.get_by_label_contains("18.12.2026").click();
    harness.run();

    assert_eq!(heading(&harness), "Übersicht");
    assert!(has_text(&harness, "Kalendereintrag bearbeiten"));
    let calendar = harness.state().calendar();
    assert_eq!(
        (calendar.date(), calendar.mode()),
        (date(2026, 12, 18), CalendarMode::Day)
    );
}

#[test]
fn a_booking_entry_with_a_title_of_its_own_shows_that_and_not_its_bookings() {
    let (harness, _worker) = showing_with_a_booking_entry_titled("de", "Probe-Shooting");

    assert_eq!(
        rows(&harness, "2026")[0],
        "Bestätigt, Fr., 18.12.2026 10:00–12:00, B, Probe-Shooting"
    );
}

#[test]
fn a_booking_cancelled_before_the_next_entries_arrive_takes_its_entry_out_of_the_list_and_the_count() {
    let (mut harness, worker) = showing_with_a_booking_entry("de");
    let mut cancelled = bookings();
    cancelled[0].booking.status = oh3_core::BookingStatus::Cancelled;

    worker.emit(StoreEvent::Bookings(cancelled));
    harness.run();

    assert_eq!(
        rows(&harness, "2026"),
        [
            "Do., 17.12.2026 10:00–11:00, A, Event, Probe",
            "Di., 1.12.2026 14:00–15:00, B, Beratung",
        ]
    );
    assert_eq!(selected(&harness, "Kalendereinträge (2)"), Some(Toggled::True));
}
