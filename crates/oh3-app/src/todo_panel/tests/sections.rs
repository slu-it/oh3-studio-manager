//! The panel's two halves: the subheadings and their counts, equal halves, a scroll area each, and the cards of the
//! bookings in editing.

use super::*;
use crate::style::TODO_SECTION_GAP;

/// `count` unpaid bookings of Anna in 2027, titled "U0", "U1", …, one per day.
fn unpaid_bookings(count: u8) -> Vec<BookingSummary> {
    (0..count)
        .map(|n| {
            let day = date(
                2027,
                1 + i8::try_from(n / 28).unwrap(),
                1 + i8::try_from(n % 28).unwrap(),
            );
            booked(100 + u128::from(n), 1, day, Confirmed, &format!("U{n}"), "")
        })
        .collect()
}

/// `count` paid bookings of Anna in editing in 2025, titled "E0", "E1", …, one per day.
fn editing_bookings(count: u8) -> Vec<BookingSummary> {
    (0..count)
        .map(|n| {
            let day = date(
                2025,
                1 + i8::try_from(n / 28).unwrap(),
                1 + i8::try_from(n % 28).unwrap(),
            );
            let mut summary = booked(200 + u128::from(n), 1, day, Editing, &format!("E{n}"), "");
            summary.booking.paid = true;
            summary
        })
        .collect()
}

/// The rect of the card whose name ends in `title`.
fn card_of(harness: &Harness<'static, OH3App>, title: &str) -> Rect {
    let found: Vec<Rect> = cards(harness)
        .into_iter()
        .filter(|(name, _)| name.ends_with(title))
        .map(|(_, rect)| rect)
        .collect();
    assert_eq!(found.len(), 1, "{title}: {found:?}");
    found[0]
}

/// The top of the subheading painted as exactly `text`; panics unless it was painted once.
fn heading_top(harness: &Harness<'static, OH3App>, text: &str) -> f32 {
    let found = painted_in_panel(harness, text);
    assert_eq!(found.len(), 1, "{text}: {found:?}");
    found[0].0.top()
}

#[rstest]
#[case::empty(0, 0, "Offene Zahlungen", "Nachbearbeitung")]
#[case::both_with_cards(3, 2, "Offene Zahlungen (3)", "Nachbearbeitung (2)")]
fn each_subheading_ends_in_the_count_of_its_list_left_out_at_zero(
    #[case] unpaid: u8,
    #[case] editing: u8,
    #[case] first: &str,
    #[case] second: &str,
) {
    let mut bookings = unpaid_bookings(unpaid);
    bookings.extend(editing_bookings(editing));
    let (harness, _worker) = app(bookings);

    let (a, b) = (heading_top(&harness, first), heading_top(&harness, second));

    assert!(a < b, "{first} at {a}, {second} at {b}");
}

#[rstest]
#[case::none(0)]
#[case::one(1)]
#[case::scrolling(30)]
fn the_halves_are_equal_whatever_the_first_list_holds(#[case] unpaid: u8) {
    let mut bookings = unpaid_bookings(unpaid);
    bookings.extend(editing_bookings(1));
    let (harness, _worker) = app(bookings);
    let first = heading_top(
        &harness,
        &if unpaid == 0 {
            "Offene Zahlungen".to_owned()
        } else {
            format!("Offene Zahlungen ({unpaid})")
        },
    );
    let second = heading_top(&harness, "Nachbearbeitung (1)");
    // The window's bottom less the panel's margin ends the second half, not the panel's own bottom: with halves too
    // tall the panel would grow past the window and still end where its content does. The first half ends a gap above
    // the second's subheading.
    let found = shaded(&harness);
    assert_eq!(
        found[1].bottom(),
        found[0].bottom(),
        "the panel is as high as the sidebar"
    );
    let bottom = found[1].bottom() - f32::from(TODO_MARGIN.bottom);

    let (upper, lower) = (second - TODO_SECTION_GAP - first, bottom - second);

    assert!((upper - lower).abs() <= 1.0, "upper half {upper}, lower half {lower}");
    assert!(upper > 100.0, "setup: {upper}");
}

#[test]
fn the_second_subheading_stays_where_it_is_when_the_first_list_empties() {
    let (mut harness, worker) = app([unpaid_bookings(2), editing_bookings(1)].concat());
    let before = heading_top(&harness, "Nachbearbeitung (1)");

    worker.emit(StoreEvent::Bookings(editing_bookings(1)));
    harness.run();

    assert!(has(&harness, "Alle Buchungen sind bezahlt"), "setup");
    assert_eq!(heading_top(&harness, "Nachbearbeitung (1)"), before);
}

#[test]
fn the_panel_says_nothing_is_in_editing_under_its_subheading_while_unpaid_cards_show() {
    let (harness, _worker) = app(unpaid_bookings(2));

    let texts = painted_in_panel(&harness, "Nichts in Nachbearbeitung");
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].0.top() > heading_top(&harness, "Nachbearbeitung"));
    assert!(!has(&harness, "Alle Buchungen sind bezahlt"));
}

/// Scrolls the wheel over `at` by `delta` points and lets the frames settle.
fn wheel(harness: &mut Harness<'static, OH3App>, at: egui::Pos2, delta: f32) {
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(10);
}

#[test]
fn each_list_scrolls_on_its_own() {
    let (mut harness, _worker) = app([unpaid_bookings(30), editing_bookings(30)].concat());
    let (unpaid, editing) = (card_of(&harness, "U0"), card_of(&harness, "E0"));

    wheel(&mut harness, unpaid.center(), -200.0);

    assert!(card_of(&harness, "U0").top() < unpaid.top());
    assert_eq!(card_of(&harness, "E0"), editing);

    wheel(&mut harness, editing.center(), -200.0);

    assert!(card_of(&harness, "E0").top() < editing.top());
}

#[test]
fn a_booking_in_both_lists_has_a_card_in_each_with_ids_of_their_own_and_the_focus_stays_in_editing() {
    let mut both = booked(5, 1, date(2027, 1, 5), Editing, "Beide", "");
    both.booking.paid = false;
    let (mut harness, worker) = app(vec![both.clone()]);
    let name = "Nachbearbeitung, Di., 5.1.2027, Anna Weber, Beide";
    let nodes: Vec<_> = harness.query_all_by_role_and_label(Role::Button, name).collect();
    assert_eq!(nodes.len(), 2, "one card per list");
    assert_ne!(nodes[0].accesskit_node().id(), nodes[1].accesskit_node().id());
    let lower = nodes
        .iter()
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap();
    let lower_top = lower.rect().top();
    lower.focus();
    harness.run();

    both.booking.paid = true;
    worker.emit(StoreEvent::Bookings(vec![both]));
    harness.run();

    let cards = cards(&harness);
    assert_eq!(cards.len(), 1, "{cards:?}");
    assert_eq!(cards[0].1.top(), lower_top);
    assert_eq!(focused_name(&harness).as_deref(), Some(name));
}

#[test]
fn a_booking_in_editing_has_a_card_in_the_order_of_the_list_and_is_never_overdue() {
    let mut older = in_editing();
    older.booking.id = booking_id(7);
    older.booking.day = date(2026, 12, 10);
    // Unpaid, past and in editing: a card in each list, overdue in the first only.
    let mut both = booked(6, 1, date(2026, 12, 14), Editing, "Beides", "");
    both.booking.paid = false;
    let (harness, _worker) = app(vec![in_editing(), older, both]);

    assert_eq!(
        card_names(&harness),
        [
            "Nachbearbeitung, Mo., 14.12.2026, Anna Weber, Beides, Überfällig",
            "Nachbearbeitung, Do., 10.12.2026, Bert Braun, Nachlauf",
            "Nachbearbeitung, Mo., 14.12.2026, Anna Weber, Beides",
            IN_EDITING,
        ]
    );
    let visuals = harness.ctx.global_style().visuals.clone();
    assert_ne!(visuals.warn_fg_color, visuals.text_color(), "setup");
    assert_eq!(
        colours_in_panel(&harness, "Mo., 14.12.2026"),
        [visuals.warn_fg_color, visuals.text_color()]
    );
    assert_eq!(colours_in_panel(&harness, "Do., 10.12.2026"), [visuals.text_color()]);
    assert_eq!(colours_in_panel(&harness, "Di., 15.12.2026"), [visuals.text_color()]);
}

#[test]
fn the_next_tab_after_the_last_unpaid_card_focuses_the_first_card_in_editing() {
    let (mut harness, _worker) = app([unpaid_bookings(2), editing_bookings(2)].concat());
    harness
        .get_by_role_and_label(Role::Button, "Bestätigt, Sa., 2.1.2027, Anna Weber, U1")
        .focus();
    harness.run();

    harness.key_press(Key::Tab);
    harness.run();

    assert_eq!(
        focused_name(&harness).as_deref(),
        Some("Nachbearbeitung, Mi., 1.1.2025, Anna Weber, E0")
    );
}
