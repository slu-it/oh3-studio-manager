//! The entries' table: the date and the time in one column, and every column sorts.

use super::tables::{has_title, painted, rows, showing};
use super::*;
use rstest::rstest;

/// Anna's page on the Entries segment, in `locale`: "Probe" on 17 December and "Beratung" on 1 December.
fn entries_page(locale: &str, size: egui::Vec2) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = showing(locale, size);
    click(
        &mut harness,
        if locale == "de" {
            "Kalendereinträge (2)"
        } else {
            "Calendar entries (2)"
        },
    );
    (harness, worker)
}

/// The titles of the entries' rows, top to bottom.
fn order(harness: &Harness<'static, OH3App>) -> Vec<&'static str> {
    rows(harness, "2026")
        .into_iter()
        .map(|name| if name.contains("Probe") { "Probe" } else { "Beratung" })
        .collect()
}

#[rstest]
#[case::german("de", "Datum & Uhrzeit", "Do., 17.12.2026 10:00–11:00, A, Event, Probe")]
#[case::english("en", "Date & time", "Thu 17 Dec 2026 10:00–11:00, A, Event, Probe")]
fn the_date_and_the_time_are_one_column(#[case] locale: &str, #[case] title: &str, #[case] row: &str) {
    let (harness, _worker) = entries_page(locale, SIZE);

    assert!(has_title(&harness, Role::Button, title), "{title}");
    assert_eq!(rows(&harness, "2026")[0], row);
    for gone in ["Zeit", "Time"] {
        assert!(!painted(&harness, gone), "{gone}");
    }
}

#[test]
fn a_click_on_a_title_sorts_by_the_column_and_a_second_one_reverses_it() {
    let (mut harness, _worker) = entries_page("de", SIZE);
    assert_eq!(order(&harness), ["Probe", "Beratung"]);

    click(&mut harness, "Titel");
    assert_eq!(order(&harness), ["Beratung", "Probe"]);

    click(&mut harness, "Titel, aufsteigend sortiert");
    assert_eq!(order(&harness), ["Probe", "Beratung"]);
}

#[test]
fn the_sort_of_the_entries_survives_a_visit_to_the_bookings_and_each_segment_keeps_its_own() {
    let (mut harness, _worker) = entries_page("de", SIZE);
    click(&mut harness, "Titel");

    click(&mut harness, "Buchungen (3)");
    assert!(has_title(&harness, Role::Button, "Datum, absteigend sortiert"));
    click(&mut harness, "Kalendereinträge (2)");

    assert_eq!(order(&harness), ["Beratung", "Probe"]);
}

#[rstest]
#[case::another_customer(true)]
#[case::another_page(false)]
fn a_new_visit_starts_newest_first(#[case] another_customer: bool) {
    let (mut harness, worker) = entries_page("de", SIZE);
    click(&mut harness, "Titel");
    assert_eq!(order(&harness), ["Beratung", "Probe"]);

    let away = if another_customer {
        Page::Customer(customer_id(2))
    } else {
        Page::Overview
    };
    harness.state_mut().go(away);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), super::tables::entries()));
    harness.run();
    click(&mut harness, "Kalendereinträge (2)");

    assert_eq!(order(&harness), ["Probe", "Beratung"]);
}

/// A window in which only the columns of rank 0 fit: the share columns of the other ranks are dropped.
#[test]
fn in_a_narrow_window_the_combined_column_stays_when_the_columns_of_a_higher_rank_go() {
    let (harness, _worker) = entries_page("de", SMALL);

    for gone in ["Studio", "Eintragsart"] {
        assert!(!has_title(&harness, Role::Button, gone), "{gone}");
    }
    assert!(has_title(&harness, Role::Button, "Datum & Uhrzeit"));
    assert_eq!(order(&harness), ["Probe", "Beratung"]);
}

#[test]
fn every_column_title_is_a_button() {
    let (harness, _worker) = entries_page("de", SIZE);

    for title in ["Status", "Datum & Uhrzeit", "Studio", "Eintragsart", "Titel"] {
        assert!(has_title(&harness, Role::Button, title), "{title}");
    }
}
