//! What stays while the page is shown: the order, the focus and the place of the page; and a customer with very many bookings.

use super::*;
use crate::test_support::focused_name;

/// `count` bookings of customer `customer`, numbered from `first`, on consecutive days from 2020, titled "Titel n".
fn many(customer: u128, first: u128, count: u128) -> Vec<BookingSummary> {
    (0..count)
        .map(|n| {
            let day = date(2020, 1, 1) + jiff::Span::new().days(i64::try_from(n).unwrap());
            booked(first + n, customer, day, Confirmed, &format!("Titel {}", first + n), "")
        })
        .collect()
}

/// The top of the node labelled `label`.
fn top(harness: &Harness<'static, OH3App>, label: &str) -> f32 {
    harness.get_by_label_contains(label).rect().top()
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

/// The place of the page's heading.
fn heading_rect(harness: &Harness<'static, OH3App>) -> Rect {
    harness.get_by_role(Role::Heading).rect()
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
