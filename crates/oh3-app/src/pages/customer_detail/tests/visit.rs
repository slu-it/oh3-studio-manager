//! What belongs to a visit: the segment, the order and the scroll position; and a customer with very many bookings.

use super::*;
use egui::Key;
use egui::accesskit::Toggled;
use oh3_storage::Upcoming;
use oh3_ui::test_support::focused_name;
use rstest::rstest;

/// `count` bookings of customer `customer`, numbered from `first`, on consecutive days from 2020, titled "Titel n".
fn many(customer: u128, first: u128, count: u128) -> Vec<BookingSummary> {
    (0..count)
        .map(|n| {
            let day = date(2020, 1, 1) + jiff::Span::new().days(i64::try_from(n).unwrap());
            booked(first + n, customer, day, Confirmed, &format!("Titel {}", first + n), "")
        })
        .collect()
}

fn selected(harness: &Harness<'static, OH3App>, label: &str) -> Option<Toggled> {
    harness
        .query_all_by_role_and_label(Role::Button, label)
        .find_map(|node| node.accesskit_node().toggled())
}

/// The top of the node labelled `label`.
fn top(harness: &Harness<'static, OH3App>, label: &str) -> f32 {
    harness.get_by_label_contains(label).rect().top()
}

#[test]
fn the_segment_and_the_order_are_for_the_visit_and_a_new_visit_starts_with_the_bookings_newest_first() {
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), many(1, 1, 3));
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![]));
    harness.run();
    click(&mut harness, "Titel");
    assert!(
        top(&harness, "Titel 1,") < top(&harness, "Titel 3,"),
        "setup: oldest first"
    );
    click(&mut harness, "Kalendereinträge (0)");
    assert_eq!(selected(&harness, "Kalendereinträge (0)"), Some(Toggled::True), "setup");

    harness.state_mut().go(Page::Customers);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();

    assert_eq!(selected(&harness, "Buchungen (3)"), Some(Toggled::True));
    assert!(
        top(&harness, "Titel 3,") < top(&harness, "Titel 1,"),
        "newest first again"
    );
}

#[test]
fn another_customer_starts_with_the_bookings_newest_first_too() {
    let mut bookings = many(1, 1, 3);
    bookings.extend(many(2, 10, 3));
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), bookings);
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![]));
    harness.run();
    click(&mut harness, "Titel");
    click(&mut harness, "Kalendereinträge (0)");

    harness.state_mut().go(Page::Customer(customer_id(2)));
    harness.run();

    assert_eq!(selected(&harness, "Buchungen (3)"), Some(Toggled::True));
    assert!(top(&harness, "Titel 12,") < top(&harness, "Titel 10,"));
}

#[test]
fn the_segment_and_the_order_stay_while_the_lists_change_during_the_visit() {
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), many(1, 1, 3));
    click(&mut harness, "Titel");

    worker.emit(StoreEvent::Bookings(many(1, 1, 4)));
    harness.run();

    assert!(top(&harness, "Titel 1,") < top(&harness, "Titel 4,"));
}

/// Scrolls the table by `points` with the wheel over its rows.
fn scroll(harness: &mut Harness<'static, OH3App>, points: f32) {
    wheel(harness, egui::pos2(700.0, 600.0), points);
}

#[test]
fn a_customer_with_2000_bookings_draws_only_the_rows_in_view_and_scrolls_to_the_oldest() {
    let (mut harness, _worker) = page_at("de", SIZE, 1, people(), many(1, 1, 2000));

    let rows = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.accesskit_node().label().is_some_and(|l| l.contains("Titel")))
        .count();
    assert!(rows < 30, "{rows} rows drawn");
    harness.get_by_label_contains("Titel 2000,");
    harness.get_by_role_and_label(Role::Button, "Buchungen (2000)");
    scroll(&mut harness, 48.0 * 1990.0);
    harness.get_by_label_contains("Titel 1,");
}

#[test]
fn in_the_smallest_window_the_page_scrolls_to_a_table_of_three_rows_under_the_segments() {
    let (mut harness, _worker) = page_at("de", SMALL, 1, people(), many(1, 1, 20));

    let title = rect(&harness, "Anna Weber").center();
    wheel(&mut harness, title, 2000.0);

    let segments = button(&harness, "Buchungen (20)");
    let end = SMALL.y - 28.0;
    // The control, 20 points of space, the titles and three rows, in all 252 points.
    assert!(((end - segments.top()) - 252.0).abs() < 1.0, "{segments:?}");
}

#[test]
fn each_visit_and_each_customer_starts_at_the_top() {
    let mut bookings = many(1, 1, 200);
    bookings.extend(many(2, 1000, 200));
    let (mut harness, _worker) = page_at("de", SIZE, 1, people(), bookings);
    scroll(&mut harness, 3000.0);
    assert!(
        harness.query_by_label_contains("Titel 200,").is_none(),
        "setup: scrolled away"
    );

    harness.state_mut().go(Page::Customer(customer_id(2)));
    harness.run();
    harness.get_by_label_contains("Titel 1199,");
    scroll(&mut harness, 3000.0);
    harness.state_mut().go(Page::Customers);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(2)));
    harness.run();

    harness.get_by_label_contains("Titel 1199,");
}

#[test]
fn a_row_keeps_the_focus_when_bookings_come_before_it() {
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), many(1, 1, 3));
    harness.get_by_label_contains("Titel 2,").focus();
    harness.run();
    assert_eq!(
        focused_name(&harness).as_deref().map(|n| n.contains("Titel 2,")),
        Some(true),
        "setup"
    );

    let mut more = many(1, 1, 3);
    more.extend(many(1, 10, 2).into_iter().map(|mut b| {
        b.booking.day =
            date(2030, 1, 1) + jiff::Span::new().days(i64::from(u8::try_from(b.booking.id.0.as_u128()).unwrap()));
        b
    }));
    worker.emit(StoreEvent::Bookings(more));
    harness.run();

    assert!(focused_name(&harness).is_some_and(|name| name.contains("Titel 2,")));
}

#[test]
fn tab_reaches_every_control_of_the_page_in_the_smallest_window_and_keeps_it_in_view() {
    let (mut harness, worker) = page_at("de", SMALL, 1, people(), many(1, 1, 6));
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![]));
    harness.run();
    // The page: right of the sidebar, inside the margins around it and the harness's.
    let view = Rect::from_min_max(egui::pos2(312.0, 28.0), egui::pos2(SMALL.x - 32.0, SMALL.y - 28.0)).expand(1.0);

    let mut seen = Vec::new();
    for _ in 0..60 {
        harness.key_press(Key::Tab);
        // The page and the table move to it over some frames.
        harness.run_steps(40);
        // The method path clippy suggests is not general enough over the node's lifetime and does not compile.
        #[allow(clippy::redundant_closure_for_method_calls)]
        let node = harness.query_by(|node| node.is_focused());
        let Some(node) = node else { continue };
        let name = node.accesskit_node().label().unwrap_or_default();
        let rect = node.rect();
        if rect.right() > 290.0 {
            let shown = rect.intersect(view);
            assert!(
                shown.height() >= rect.height().min(44.0) - 1.0 && shown.width() >= 44.0,
                "{name} is not in view: {rect:?} {view:?}"
            );
        }
        seen.push(name);
    }
    for name in [
        "Löschen",
        "Bearbeiten",
        "Neue Buchung",
        "E-Mail kopieren",
        "Telefon kopieren",
        "Buchungen (6)",
        "Kalendereinträge (0)",
    ] {
        assert!(seen.iter().any(|seen| seen == name), "{name} not reached: {seen:?}");
    }
    // Every row is reached; each is found by the date in its name.
    for day in 1..=6 {
        let name = format!(" {day}.1.2020");
        assert!(
            seen.iter().any(|seen| seen.contains(&name)),
            "{name} not reached: {seen:?}"
        );
    }
}

#[test]
fn the_entries_table_starts_at_the_top_in_each_visit() {
    let day = |n: i64| date(2020, 1, 1) + jiff::Span::new().days(n);
    let entries: Vec<CalendarEntry> = (0..200)
        .map(|n| {
            super::tables::entry(
                u128::try_from(n).unwrap() + 1,
                day(n),
                ("10:00", "11:00"),
                1,
                "Probe",
                None,
            )
        })
        .collect();
    let (mut harness, worker) = page_at("de", SIZE, 1, people(), vec![]);
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), entries.clone()));
    harness.run();
    click(&mut harness, "Kalendereinträge (200)");
    let newest = day(199);
    let first = format!("{}.{}.{}", newest.day(), newest.month(), newest.year());
    harness.get_by_label_contains(&first);
    scroll(&mut harness, 3000.0);
    assert!(
        harness.query_by_label_contains(&first).is_none(),
        "setup: scrolled away"
    );

    harness.state_mut().go(Page::Customers);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();
    // The worker answers the new watch.
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), entries));
    harness.run();
    click(&mut harness, "Kalendereinträge (200)");

    harness.get_by_label_contains(&first);
}

#[test]
fn tab_brings_the_segments_into_view_on_a_page_whose_facts_fill_the_window() {
    let raw = oh3_core::RawCustomer {
        name: "Veranstaltungsgesellschaft für Hochzeiten und andere große Feste am See mbH".to_owned(),
        email: format!("{}@example.com", "lange.adresse".repeat(3)),
        phone: "+49 30 1234".to_owned(),
        notes: "1\n2\n3\n4\n5".to_owned(),
    };
    let mut people = people();
    people[0].details = oh3_core::CustomerDetails::parse(&raw).unwrap();
    let (mut harness, _worker) = page_at("de", SMALL, 1, people, many(1, 1, 6));
    let view = 28.0..=SMALL.y - 28.0;
    assert!(
        button(&harness, "Buchungen (6)").bottom() > *view.end(),
        "setup: in view already"
    );
    harness.get_by_role_and_label(Role::Button, "Telefon kopieren").focus();
    harness.run_steps(40);

    harness.key_press(Key::Tab);
    harness.run_steps(40);

    assert_eq!(focused_name(&harness).as_deref(), Some("Buchungen (6)"));
    let segment = button(&harness, "Buchungen (6)");
    assert!(
        view.contains(&segment.top()) && view.contains(&segment.bottom()),
        "{segment:?} {view:?}"
    );
}

#[test]
fn the_page_stays_where_the_wheel_put_it_while_a_row_keeps_the_focus() {
    let notes = (1..=5).map(|n| format!("Zeile {n}")).collect::<Vec<_>>().join("\n");
    let (mut harness, worker) = page_at("de", SMALL, 1, super::facts::with_notes(&notes), many(1, 1, 6));
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![]));
    harness.run();
    let top = rect(&harness, "Anna Weber").top();
    for _ in 0..40 {
        harness.key_press(Key::Tab);
        harness.run_steps(40);
        if focused_name(&harness).is_some_and(|name| name.contains(" 1.1.2020")) {
            break;
        }
    }
    assert!(
        focused_name(&harness).is_some_and(|name| name.contains(" 1.1.2020")),
        "setup: the last row has the focus"
    );
    let scrolled = rect(&harness, "Anna Weber").top();
    assert!(
        scrolled < top - 20.0,
        "setup: the page followed the focus: {top} to {scrolled}"
    );

    // Over the facts, not over the table, whose own area would take the wheel.
    wheel(&mut harness, egui::pos2(700.0, 60.0), -30.0);

    let moved = rect(&harness, "Anna Weber").top() - scrolled;
    assert!((moved - 30.0).abs() < 2.0, "the page moved by {moved}, not by 30");
}

/// Twelve lines of notes, more than show at once.
fn twelve_lines() -> String {
    (1..=12).map(|n| format!("Zeile {n}")).collect::<Vec<_>>().join("\n")
}

/// The place of the page's heading.
fn heading_rect(harness: &Harness<'static, OH3App>) -> Rect {
    harness.get_by_role(Role::Heading).rect()
}

#[test]
fn coming_back_to_a_customer_whose_page_was_scrolled_shows_it_from_its_top() {
    let (mut harness, _worker) = page_at("de", SMALL, 1, people(), many(1, 1, 20));
    let first = heading_rect(&harness);
    wheel(&mut harness, first.center(), 2000.0);
    assert!(heading_rect(&harness).top() < first.top() - 5.0, "setup: not scrolled");

    harness.state_mut().go(Page::Customers);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();

    assert_eq!(heading_rect(&harness), first);
}

#[rstest]
#[case::another_customer(2)]
#[case::the_same_customer_again(1)]
fn the_notes_start_at_their_top_after_those_of_the_last_visit_were_scrolled(#[case] next: u128) {
    let notes = twelve_lines();
    let mut both = super::facts::with_notes(&notes);
    both[1].details = both[0].details.clone();
    let expected = rect(&page_at("de", SIZE, next, both.clone(), vec![]).0, &notes);
    let (mut harness, _worker) = page_at("de", SIZE, 1, both, vec![]);
    let shown = rect(&harness, &notes);
    wheel(&mut harness, shown.left_top() + vec2(20.0, 30.0), 2000.0);
    assert!(
        rect(&harness, &notes).top() < shown.top() - 100.0,
        "setup: not scrolled"
    );

    harness.state_mut().go(Page::Customers);
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(next)));
    harness.run();

    assert_eq!(rect(&harness, &notes), expected);
}

#[test]
fn a_page_scrolled_to_its_end_fits_the_window_again_once_that_is_large_enough() {
    // Notes of five lines: the taller the page, the further it scrolls.
    let anna = || super::facts::with_notes("1\n2\n3\n4\n5");
    let expected = heading_rect(&page_at("de", SIZE, 1, anna(), many(1, 1, 20)).0);
    let (mut harness, _worker) = page_at("de", SMALL, 1, anna(), many(1, 1, 20));
    let first = heading_rect(&harness);
    wheel(&mut harness, first.center(), 2000.0);
    assert!(heading_rect(&harness).top() < first.top() - 50.0, "setup: not scrolled");

    harness.set_size(SIZE);
    harness.run();

    assert_eq!(heading_rect(&harness), expected);
}

#[test]
fn in_the_smallest_window_three_bookings_are_whole_at_the_pages_end_and_nothing_scrolls_in_the_table() {
    let (mut harness, _worker) = page_at("de", SMALL, 1, people(), many(1, 1, 3));
    let title = heading_rect(&harness).center();
    wheel(&mut harness, title, 2000.0);

    let rows = |harness: &Harness<'static, OH3App>| {
        [3, 2, 1].map(|day| harness.get_by_label_contains(&format!(" {day}.1.2020, ")).rect())
    };
    let before = rows(&harness);
    let view = button(&harness, "Buchungen (3)").bottom()..=SMALL.y - 28.0;
    for row in before {
        assert!(
            view.contains(&row.top()) && view.contains(&(row.bottom() - 0.1)),
            "{row:?} {view:?}"
        );
    }
    wheel(&mut harness, before[1].center(), 100.0);
    assert_eq!(rows(&harness), before, "the rows scrolled");
}

#[rstest]
#[case::the_bookings(false)]
#[case::the_entries(true)]
fn tab_from_the_last_visible_row_brings_the_next_one_into_view_on_a_page_scrolled_to_its_top(#[case] entries: bool) {
    let notes = super::facts::with_notes("1\n2\n3\n4\n5");
    let (mut harness, worker) = page_at("de", SMALL, 1, notes, many(1, 1, 20));
    let of_day = |n: u32| {
        let day = date(2020, 1, 1) + jiff::Span::new().days(n - 1);
        super::tables::entry(n.into(), day, ("10:00", "11:00"), 1, "Probe", None)
    };
    worker.emit(StoreEvent::CustomerEntries(
        customer_id(1),
        (1..=20).map(of_day).collect(),
    ));
    harness.run();
    // Three rows show, the newest first: 20, 19 and 18 January 2020. The last control of the third one is its trash, where
    // it has one.
    let (segment, last) = if entries {
        click(&mut harness, "Kalendereinträge (20)");
        ("Kalendereinträge (20)", "Sa., 18.1.2020")
    } else {
        (
            "Buchungen (20)",
            "Buchung von Anna Weber am Samstag, 18. Januar 2020 löschen",
        )
    };
    let first = heading_rect(&harness);
    wheel(&mut harness, first.center(), 2000.0);
    harness.get_by_label_contains(last).focus();
    harness.run_steps(40);
    assert!(
        focused_name(&harness).is_some_and(|name| name.contains(last)),
        "setup: {:?}",
        focused_name(&harness)
    );
    wheel(&mut harness, egui::pos2(700.0, 60.0), -2000.0);
    assert_eq!(heading_rect(&harness), first, "setup: not at the top");

    harness.key_press(Key::Tab);
    harness.run_steps(40);

    let name = focused_name(&harness).unwrap_or_default();
    assert!(name.contains("Fr., 17.1.2020"), "{name}");
    let row = harness.get_by_label(&name).rect();
    let view = button(&harness, segment).bottom()..=SMALL.y - 28.0;
    assert!(
        view.contains(&row.top()) && view.contains(&(row.bottom() - 0.1)),
        "{row:?} {view:?}"
    );
}

#[rstest]
// Without notes the table begins so far up that the dialog's buttons lie over it.
#[case::the_edit_sheet("Bearbeiten", "1\n2\n3\n4\n5")]
#[case::the_delete_dialog("Löschen", "")]
fn the_page_behind_a_sheet_stays_in_place_while_tab_moves_the_focus_in_it(#[case] opens: &str, #[case] notes: &str) {
    let notes = super::facts::with_notes(notes);
    let (mut harness, worker) = page_at("de", SMALL, 1, notes, many(1, 1, 20));
    let first = heading_rect(&harness);
    click(&mut harness, opens);
    // The check the dialog waits for; its Delete button is enabled then.
    let nothing = Upcoming {
        bookings: 0,
        entries: 0,
    };
    worker.emit(StoreEvent::CustomerUpcoming(customer_id(1), nothing));
    harness.run();
    let table = button(&harness, "Buchungen (20)").top();

    let mut over_the_table = 0;
    for _ in 0..8 {
        harness.key_press(Key::Tab);
        harness.run_steps(40);
        // The method path clippy suggests is not general enough over the node's lifetime and does not compile.
        #[allow(clippy::redundant_closure_for_method_calls)]
        let focused = harness.query_by(|node| node.is_focused()).map(|node| node.rect());
        over_the_table += i32::from(focused.is_some_and(|rect| rect.center().y > table));
        assert_eq!(heading_rect(&harness), first, "{:?}", focused_name(&harness));
    }
    assert!(over_the_table > 0, "setup: no control lies over the table");
    click(&mut harness, "Abbrechen");
    assert_eq!(heading_rect(&harness), first);
}
