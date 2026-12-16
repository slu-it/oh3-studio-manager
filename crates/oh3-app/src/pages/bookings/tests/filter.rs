//! The status filter, the search and what an empty table says.

use super::*;
use crate::test_support::{press, type_text};

fn type_in_search(harness: &mut Harness<'static, OH3App>, text: &str) {
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    type_text(harness, text);
}

fn pick_status(harness: &mut Harness<'static, OH3App>, current: &str, status: &str) {
    harness.get_by_role_and_label(Role::ComboBox, current).click();
    harness.run();
    click(harness, status);
}

#[test]
fn the_status_filter_keeps_one_status_and_all_statuses_takes_it_off() {
    let (mut harness, _worker) = page();
    click(&mut harness, "Alle");

    pick_status(&mut harness, "Alle Status", "Bezahlt");
    assert_eq!(rows(&harness), [WEIHNACHT]);
    harness.get_by_role_and_label(Role::ComboBox, "Bezahlt");

    pick_status(&mut harness, "Bezahlt", "Alle Status");
    assert_eq!(rows(&harness), [ALT, PORTRAETS, HOCHZEIT, ANGEFRAGT, WEIHNACHT]);
}

#[test]
fn the_period_the_status_and_the_search_combine() {
    let (mut harness, _worker) = page();
    pick_status(&mut harness, "Alle Status", "Bezahlt");
    assert_eq!(rows(&harness), [WEIHNACHT], "upcoming and paid");

    click(&mut harness, "Vergangen");
    assert_eq!(rows(&harness), Vec::<String>::new(), "past and paid");
    assert!(has_text(&harness, "Keine Treffer"));

    click(&mut harness, "Alle");
    type_in_search(&mut harness, "bert");
    assert_eq!(rows(&harness), [WEIHNACHT], "all, paid, bert");
    pick_status(&mut harness, "Bezahlt", "Alle Status");
    assert_eq!(rows(&harness), [ANGEFRAGT, WEIHNACHT], "all, any status, bert");
}

#[test]
fn the_search_finds_the_customer_the_title_and_the_note_at_every_keystroke() {
    let mut list = bookings();
    list[3].booking.details = oh3_core::BookingInfo::parse(&oh3_core::RawBooking {
        title: "Alt".to_owned(),
        note: "Rechnung offen".to_owned(),
        people: String::new(),
    })
    .unwrap();
    let (mut harness, _worker) = page_at("de", WIDE, list);
    click(&mut harness, "Alle");

    type_in_search(&mut harness, "anna");
    assert_eq!(rows(&harness), [PORTRAETS, HOCHZEIT], "customer");
    harness.get_by_role(Role::TextInput).type_text(" hoch");
    harness.run();
    assert_eq!(rows(&harness), [HOCHZEIT], "customer and title words");
    harness.get_by_role(Role::TextInput).focus();
    press(&mut harness, egui::Key::Escape);
    type_in_search(&mut harness, "rechnung");
    assert_eq!(rows(&harness), [ALT], "note");
    press(&mut harness, egui::Key::Escape);
    type_in_search(&mut harness, "gone");
    assert_eq!(rows(&harness), [ALT], "a deleted customer's name");
}

#[test]
fn the_search_field_has_its_hint_and_the_clear_button_in_both_languages() {
    let (mut harness, _worker) = page();
    assert_eq!(hint(&harness).as_deref(), Some("Kunde, Titel oder Notiz suchen"));
    type_in_search(&mut harness, "x");
    assert_eq!(content_buttons(&harness, "Suche leeren").len(), 1);

    let (harness, _worker) = page_at("en", WIDE, bookings());
    assert_eq!(hint(&harness).as_deref(), Some("Search customer, title or note"));
}

#[test]
fn cmd_f_focuses_the_search() {
    let (mut harness, _worker) = page();
    assert_eq!(focused_role(&harness), None, "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    harness.run();

    assert_eq!(focused_role(&harness), Some(Role::TextInput));
}

#[test]
fn an_empty_table_says_why_by_period_search_and_status() {
    let say = |harness: &Harness<'static, OH3App>| {
        [
            "Keine anstehenden Buchungen",
            "Keine vergangenen Buchungen",
            "Noch keine Buchungen",
            "Keine Treffer",
        ]
        .into_iter()
        .filter(|text| has_text(harness, text))
        .collect::<Vec<_>>()
    };
    let (mut harness, _worker) = page_at("de", WIDE, Vec::new());
    assert_eq!(say(&harness), ["Keine anstehenden Buchungen"], "upcoming");
    click(&mut harness, "Vergangen");
    assert_eq!(say(&harness), ["Keine vergangenen Buchungen"], "past");
    click(&mut harness, "Alle");
    assert_eq!(say(&harness), ["Noch keine Buchungen"], "all");
    type_in_search(&mut harness, "x");
    assert_eq!(say(&harness), ["Keine Treffer"], "a search");
    press(&mut harness, egui::Key::Escape);
    pick_status(&mut harness, "Alle Status", "Bezahlt");
    assert_eq!(say(&harness), ["Keine Treffer"], "a status");
}

#[test]
fn the_empty_texts_are_english_in_english() {
    let (mut harness, _worker) = page_at("en", WIDE, Vec::new());
    assert!(has_text(&harness, "No upcoming bookings"));
    click(&mut harness, "Past");
    assert!(has_text(&harness, "No past bookings"));
    click(&mut harness, "All");
    assert!(has_text(&harness, "No bookings yet"));
    type_in_search(&mut harness, "x");
    assert!(has_text(&harness, "No matches"));
}
