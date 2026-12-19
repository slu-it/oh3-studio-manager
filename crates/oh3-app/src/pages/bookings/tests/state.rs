//! What the page keeps, when it works its rows out, how it follows the clock, and the hostile lists.

use super::*;
use oh3_ui::test_support::type_text;
use std::sync::atomic::{AtomicI64, Ordering};

#[test]
fn period_filter_search_and_order_survive_a_visit_to_another_page_not_a_restart() {
    let (mut harness, _worker) = page();
    click(&mut harness, "Vergangen");
    toggle_status(&mut harness, "Storniert");
    toggle_status(&mut harness, "Abgeschlossen");
    click(&mut harness, "Kunde");
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    type_text(&mut harness, "o");
    let before = rows(&harness);
    assert_eq!(before, [ALT], "setup");
    let filter = "Status: Angefragt, Bestätigt, Nachbearbeitung, Storniert";
    assert_eq!(combos(&harness), [filter, ANY], "setup");

    click_sidebar(&mut harness, "Studios");
    assert!(!has_text(&harness, "Kunde, aufsteigend sortiert"), "setup: away");
    click_sidebar(&mut harness, "Buchungen");

    assert_eq!(selected(&harness, &["Anstehend", "Vergangen", "Alle"]), ["Vergangen"]);
    assert!(has_text(&harness, "Kunde, aufsteigend sortiert"));
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("o"));
    assert_eq!(combos(&harness), [filter, ANY]);
    assert_eq!(rows(&harness), before);
}

#[test]
fn the_rows_are_worked_out_again_only_for_a_new_list_period_filter_search_or_sort() {
    let (mut harness, worker) = page();
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(harness.state().bookings_state().computed(), 1, "three more frames");

    worker.emit(StoreEvent::Bookings(bookings()));
    harness.run();
    assert_eq!(harness.state().bookings_state().computed(), 2, "a new booking list");

    worker.emit(StoreEvent::Customers(people()));
    harness.run();
    assert_eq!(harness.state().bookings_state().computed(), 3, "a new customer list");

    click(&mut harness, "Alle");
    assert_eq!(harness.state().bookings_state().computed(), 4, "a period");

    click(&mut harness, "Titel");
    assert_eq!(harness.state().bookings_state().computed(), 5, "a sort");

    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    type_text(&mut harness, "a");
    assert_eq!(harness.state().bookings_state().computed(), 6, "a search");

    open_status_filter(&mut harness);
    harness.get_by_role_and_label(Role::CheckBox, "Nachbearbeitung").click();
    harness.run();
    assert_eq!(harness.state().bookings_state().computed(), 7, "a status");
}

static NOW: AtomicI64 = AtomicI64::new(0);

fn the_clock() -> Timestamp {
    Timestamp::from_second(NOW.load(Ordering::SeqCst)).unwrap()
}

#[test]
fn past_midnight_the_lists_move_on_with_the_next_frame() {
    // 23:30 on the 16th in Berlin; the clock is read in every frame.
    NOW.store(
        "2026-12-16T22:30:00Z".parse::<Timestamp>().unwrap().as_second(),
        Ordering::SeqCst,
    );
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_settings(week_settings(), oh3_core::Language::German)
        .with_clock(the_clock);
    let mut harness = Harness::builder()
        .with_size(WIDE)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![studio(1, "Studio 1"), studio(2, "Studio 2")]));
    worker.emit(StoreEvent::Customers(people()));
    worker.emit(StoreEvent::Bookings(bookings()));
    harness.run();
    click_sidebar(&mut harness, "Buchungen");
    assert_eq!(rows(&harness), [HOCHZEIT, ANGEFRAGT, WEIHNACHT], "before midnight");

    NOW.store(
        "2026-12-16T23:30:00Z".parse::<Timestamp>().unwrap().as_second(),
        Ordering::SeqCst,
    );
    harness.run();

    assert_eq!(rows(&harness), [ANGEFRAGT, WEIHNACHT], "the 16th is past on the 17th");
    click(&mut harness, "Vergangen");
    assert_eq!(rows(&harness), [HOCHZEIT, PORTRAETS]);
}

#[test]
fn the_page_asks_for_a_frame_at_least_every_minute_so_that_midnight_is_noticed() {
    let (harness, _worker) = page();

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(delay <= std::time::Duration::from_secs(60), "{delay:?}");
}

#[test]
fn the_keyboard_focus_stays_with_a_booking_when_rows_move() {
    let (mut harness, worker) = page();
    harness.get_by_role_and_label(Role::Button, ANGEFRAGT).focus();
    harness.run();

    let mut list = bookings();
    list.push(booked(6, 1, date(2026, 12, 17), Confirmed, "Neu", ""));
    worker.emit(StoreEvent::Bookings(list));
    harness.run();

    let neu = "Bestätigt, Nicht bezahlt, Do., 17.12.2026, Anna Weber, Neu, Noch keine Kalendereinträge";
    assert_eq!(
        shown(&harness, &[HOCHZEIT, neu, ANGEFRAGT]),
        [HOCHZEIT, neu, ANGEFRAGT],
        "setup: the new booking moved in above"
    );
    assert_eq!(oh3_ui::test_support::focused_name(&harness).as_deref(), Some(ANGEFRAGT));
}

/// `n` bookings of Anna on consecutive days from the 16th, titled "Buchung 0000" …
fn many(n: u128) -> Vec<BookingSummary> {
    (0..n)
        .map(|i| {
            let day = date(2026, 12, 16).saturating_add(jiff::Span::new().days(i64::try_from(i).unwrap()));
            booked(i + 1, 1, day, Confirmed, &format!("Buchung {i:04}"), "")
        })
        .collect()
}

#[test]
fn ten_thousand_bookings_draw_only_the_rows_in_view_and_are_worked_out_once() {
    let (harness, _worker) = page_at("de", WIDE, many(10_000));

    let buttons = harness.query_all_by_role(Role::Button).count();
    assert!(buttons < 80, "{buttons} buttons in the tree");
    harness.get_by_label_contains("Buchung 0000");
    assert_eq!(harness.state().bookings_state().computed(), 1);
}

#[test]
fn a_booking_with_thirty_entries_is_cut_inside_its_cell_and_the_icons_stay() {
    let mut booking = booked(1, 1, date(2026, 12, 16), Confirmed, "Fotoreise", "");
    for hour in 0..30u8 {
        booking = with_entry(booking, 1, hour % 12, hour % 12 + 1);
    }
    let (harness, _worker) = page_at("de", WIDE, vec![booking]);

    let row = harness
        .query_all_by_role(Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("Bestätigt, Nicht bezahlt, Mi., 16.12.2026"))
        })
        .expect("the row")
        .rect();
    let pencil = harness
        .get_by_role_and_label(
            Role::Button,
            "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 bearbeiten",
        )
        .rect();
    assert!(row.right() <= pencil.left() + 0.5, "{row:?} reaches into {pencil:?}");
    let text_right = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("Studio 1 00:00") => {
                Some(text.visual_bounding_rect().right())
            }
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    assert!(text_right > f32::MIN, "the entries were painted");
    assert!(text_right <= row.right(), "text at {text_right}, row {row:?}");
}

#[test]
fn a_title_with_a_right_to_left_override_does_not_break_the_row() {
    let list = vec![booked(1, 1, date(2026, 12, 16), Confirmed, "\u{202E}Hochzeit", "3")];
    let (harness, _worker) = page_at("de", WIDE, list);

    let name =
        "Bestätigt, Nicht bezahlt, Mi., 16.12.2026, Anna Weber, \u{202E}Hochzeit, 3, Noch keine Kalendereinträge";
    assert_eq!(shown(&harness, &[name]), [name]);
}

#[test]
fn a_customer_name_of_a_hundred_wide_characters_is_cut_inside_its_cell_and_the_icons_stay() {
    let long = "W".repeat(100);
    let (mut harness, worker) = page_at(
        "de",
        WIDE,
        vec![booked(1, 1, date(2026, 12, 16), Confirmed, "Hochzeit", "3")],
    );
    worker.emit(StoreEvent::Customers(vec![customer(1, &long, "", "")]));
    harness.run();

    let row = harness
        .query_all_by_role(Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(&format!("Bestätigt, Nicht bezahlt, Mi., 16.12.2026, {long}")))
        })
        .expect("the row")
        .rect();
    let pencil = harness
        .get_by_role_and_label(
            Role::Button,
            &format!("Buchung von {long} am Mittwoch, 16. Dezember 2026 bearbeiten"),
        )
        .rect();
    assert!(row.right() <= pencil.left() + 0.5, "{row:?} reaches into {pencil:?}");
    let text_right = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().starts_with('W') => Some(text.visual_bounding_rect().right()),
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    assert!(text_right > f32::MIN, "the name was painted");
    assert!(text_right <= row.right(), "text at {text_right}, row {row:?}");
}
