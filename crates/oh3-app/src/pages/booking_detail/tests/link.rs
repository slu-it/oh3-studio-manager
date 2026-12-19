//! Putting one of the day's standalone entries into the booking, in the list under "Eintrag zuordnen".

use super::*;
use egui::Key;
use oh3_ui::store::{Failure, FailureKind};
use oh3_ui::test_support::{customer_id, focused_name, press};

const LINK: &str = "Eintrag zuordnen";
const NONE: &str = "Keine freien Kalendereinträge an diesem Tag";

/// `entry` for the customer `n`.
fn for_customer(entry: CalendarEntry, n: u128) -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Standalone(Some(customer_id(n))),
        ..entry
    }
}

/// The day: Anna's booking 1 has the entry 1, the others are on their own: for nobody, for Bert, for Anna herself, for the
/// deleted Dora, and one that begins the day before.
fn day() -> Vec<CalendarEntry> {
    let mut night = entry(7, 1, "00:00", "02:00", "Nacht", None);
    night.time = TimeRange::new(
        oh3_core::at(date(2026, 12, 17), quarter("22:00")),
        oh3_core::at(FRIDAY, quarter("02:00")),
    )
    .unwrap();
    let mut other_booking = entry(8, 2, "08:00", "09:00", "Taufe", None);
    other_booking.link = EntryLink::Booking(booking_id(2));
    vec![
        night,
        other_booking,
        for_customer(entry(3, 2, "14:00", "15:00", "", None), 2),
        own(entry(1, 1, "10:00", "12:00", "Shooting", None)),
        entry(2, 1, "09:00", "10:00", "Miete", Some(1)),
        for_customer(entry(4, 1, "16:00", "17:00", "Probe", None), 1),
        for_customer(entry(5, 1, "18:00", "24:00", "Abend", None), 3),
    ]
}

/// The page with the list open over `entries` of the day.
fn open(entries: Vec<CalendarEntry>) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = showing(hochzeit(), entries, vec![]);
    click(&mut harness, LINK);
    (harness, worker)
}

/// The rows of the open list, top to bottom: the buttons in the layer above the page.
fn rows(harness: &Harness<'static, OH3App>) -> Vec<String> {
    let mut found: Vec<(Rect, String)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| Some((node.rect(), node.accesskit_node().label()?)))
        .filter(|(_, name)| name.starts_with(|c: char| c.is_ascii_digit()) && name.contains(": "))
        .collect();
    found.sort_by(|(a, _), (b, _)| a.top().total_cmp(&b.top()));
    found.into_iter().map(|(_, name)| name).collect()
}

const MIETE: &str = "09:00–10:00 A: Miete";
const BERT: &str = "14:00–15:00 B: Bert Braun, bisher Bert Braun";
const PROBE: &str = "16:00–17:00 A: Probe";
const ABEND: &str = "18:00–24:00 A: Abend, bisher Dora Gone (gelöscht)";

#[test]
fn the_list_has_the_days_standalone_entries_by_start_and_says_whose_customer_is_replaced() {
    let (harness, _worker) = open(day());

    assert_eq!(rows(&harness), [MIETE, BERT, PROBE, ABEND]);
    for name in [MIETE, BERT] {
        let row = button(&harness, name);
        assert!(row.height() >= 44.0, "{name}: {row:?}");
    }
}

#[test]
fn in_english_the_customer_replaced_is_the_current_one() {
    let (mut harness, worker) = page_at("en", SIZE, hochzeit());
    answer(&mut harness, &worker, day(), vec![]);

    click(&mut harness, "Link entry");

    let row = "14:00–15:00 B: Bert Braun, currently Bert Braun";
    assert!(
        harness.query_by_role_and_label(Role::Button, row).is_some(),
        "{:?}",
        rows(&harness)
    );
}

#[test]
fn a_click_on_an_entry_puts_it_into_the_booking_and_closes_the_list() {
    let (mut harness, worker) = open(day());

    click(&mut harness, BERT);

    assert_eq!(
        worker.commands(),
        [StoreCommand::LinkEntry(entry_id(3), booking_id(1), TODAY)]
    );
    assert_eq!(rows(&harness), [""; 0]);
}

#[rstest]
#[case::german("de", LINK, NONE)]
#[case::english("en", "Link entry", "No unassigned calendar entries on this day")]
fn without_a_standalone_entry_the_list_says_so(#[case] locale: &str, #[case] link: &str, #[case] none: &str) {
    let (mut harness, worker) = page_at(locale, SIZE, hochzeit());
    answer(&mut harness, &worker, vec![day().remove(3)], vec![]);

    click(&mut harness, link);

    assert!(has_text(&harness, none));
}

#[test]
fn while_the_days_entries_are_not_there_the_list_says_that_and_not_that_there_are_none() {
    let (mut harness, worker) = app("de", SIZE, vec![hochzeit()]);
    // The Overview's day is known; the page's cannot be read.
    let today = Watch {
        calendar: Some(crate::app::calendar_wiring::with_breaks(oh3_core::day_range(date(
            2026, 12, 16,
        )))),
        ..Watch::default()
    };
    worker.emit(StoreEvent::Entries(today, vec![]));
    harness.run();
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();
    worker.emit(StoreEvent::Failed(Failure::new(FailureKind::Load, "disk I/O error")));
    harness.run();

    click(&mut harness, LINK);

    assert!(!has_text(&harness, NONE));
    assert!(has_text(
        &harness,
        "Die Kalendereinträge des Tages sind noch nicht geladen"
    ));
}

#[test]
fn a_click_beside_the_list_closes_it_and_is_none_on_the_day_below() {
    let (mut harness, worker) = open(day());
    let list = button(&harness, ABEND);
    let beside = egui::pos2(SIZE.x - 60.0, BOTTOM - 40.0);
    assert!(list.right() < beside.x, "setup: {list:?} covers {beside:?}");

    oh3_ui::test_support::drag(&mut harness, beside, beside);
    assert_eq!(rows(&harness), [""; 0]);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
    assert_eq!(worker.commands(), []);

    // The next one is.
    oh3_ui::test_support::drag(&mut harness, beside, beside);
    assert!(harness.state_mut().dialogs_mut().is_open());
}

#[test]
fn while_the_list_is_open_the_days_keys_do_nothing() {
    let (mut harness, _worker) = open(day());

    for key in [Key::N, Key::Plus] {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, key);
        harness.run();
    }

    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
    assert_eq!(harness.state().booking_calendar().span(), oh3_core::HourSpan::default());
}

#[test]
fn escape_closes_the_list_and_enter_on_a_row_takes_it_the_focus_is_back_on_the_button() {
    let (mut harness, worker) = showing(hochzeit(), day(), vec![]);
    harness.get_by_role_and_label(Role::Button, LINK).focus();
    harness.run();
    press(&mut harness, Key::Enter);
    press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some(MIETE), "the first row is next");

    press(&mut harness, Key::Escape);
    assert_eq!(rows(&harness), [""; 0]);
    assert_eq!(focused_name(&harness).as_deref(), Some(LINK));

    press(&mut harness, Key::Enter);
    press(&mut harness, Key::Tab);
    press(&mut harness, Key::Enter);
    assert_eq!(
        worker.commands(),
        [StoreCommand::LinkEntry(entry_id(2), booking_id(1), TODAY)]
    );
    assert_eq!(focused_name(&harness).as_deref(), Some(LINK));
}

/// A screen reader clicks without a pointer, which would take the focus away.
#[test]
fn closing_the_list_leaves_the_focus_where_the_user_took_it_meanwhile() {
    let (mut harness, _worker) = open(day());
    harness.get_by_role_and_label(Role::Link, "Anna Weber").focus();
    harness.run();

    harness.get_by_role_and_label(Role::Button, MIETE).click_accesskit();
    harness.run();

    assert_eq!(rows(&harness), [""; 0]);
    assert_eq!(focused_name(&harness).as_deref(), Some("Anna Weber"));
}

#[test]
fn a_long_list_is_in_the_window_and_opens_at_its_top_however_it_was_left() {
    let many: Vec<CalendarEntry> = (0..30u8)
        .map(|n| {
            let time = |quarters: u8| format!("{:02}:{:02}", 8 + quarters / 4, quarters % 4 * 15);
            entry(
                u128::from(n) + 1,
                1,
                &time(n),
                &time(n + 1),
                &format!("Kalendereintrag {n}"),
                None,
            )
        })
        .collect();
    let (mut harness, _worker) = showing(hochzeit(), many, vec![]);
    harness.set_size(vec2(800.0, 500.0));
    harness.run();
    let first = "08:00–08:15 A: Kalendereintrag 0";
    let window = harness.ctx.content_rect();
    click(&mut harness, LINK);
    let top = button(&harness, first);
    assert!(window.contains_rect(top), "{top:?}");
    assert!(top.right() - top.left() <= 800.0 - 280.0, "{top:?}");

    wheel(&mut harness, top.center(), 500.0);
    let scrolled = harness
        .query_by_role_and_label(Role::Button, first)
        .map(|node| node.rect());
    assert!(
        scrolled.is_none_or(|rect| rect.top() < top.top() - 300.0),
        "{scrolled:?}"
    );
    press(&mut harness, Key::Escape);
    click(&mut harness, LINK);

    assert_eq!(button(&harness, first), top);
}

#[test]
fn a_gone_worker_shows_in_the_banner() {
    let (mut harness, worker) = open(day());
    drop(worker);

    click(&mut harness, MIETE);

    assert!(has_text(&harness, "Die Änderung konnte nicht gespeichert werden."));
}
