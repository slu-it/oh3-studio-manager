//! The page's look and the table: header, controls, titles, rows, cells and the order.

use super::*;

/// The rect of the widget, or a failed assertion naming it.
fn rect(harness: &Harness<'static, OH3App>, role: Role, label: &str) -> egui::Rect {
    let found = if label.is_empty() {
        harness.query_by_role(role)
    } else {
        harness.query_by_role_and_label(role, label)
    };
    assert!(found.is_some(), "no {role:?} {label:?} on the page");
    found.map_or(egui::Rect::NOTHING, |node| node.rect())
}

#[test]
fn the_header_has_the_title_and_the_new_booking_button_in_both_languages() {
    let (harness, _worker) = page();
    assert_eq!(
        heading_and_actions(&harness),
        ("Buchungen".to_owned(), vec!["Neue Buchung".to_owned()])
    );

    let (harness, _worker) = page_at("en", WIDE, bookings());
    assert_eq!(
        heading_and_actions(&harness),
        ("Bookings".to_owned(), vec!["New booking".to_owned()])
    );
}

#[test]
fn the_period_control_starts_on_upcoming_and_the_filter_on_every_status_but_cancelled() {
    let (harness, _worker) = page();

    assert_eq!(selected(&harness, &["Anstehend", "Vergangen", "Alle"]), ["Anstehend"]);
    assert_eq!(combos(&harness), [FOUR, ANY]);
}

#[test]
fn the_period_control_and_the_filter_are_english_in_english() {
    let (harness, _worker) = page_at("en", WIDE, bookings());

    assert_eq!(selected(&harness, &["Upcoming", "Past", "All"]), ["Upcoming"]);
    assert_eq!(
        combos(&harness),
        ["Status: Requested, Confirmed, Editing, Done", "Payment: Any payment"]
    );
}

#[test]
fn the_controls_the_search_and_the_table_are_in_this_order_from_top_to_bottom() {
    let (harness, _worker) = page();

    let period = rect(&harness, Role::Button, "Anstehend");
    let filter = rect(&harness, Role::ComboBox, FOUR);
    let search = rect(&harness, Role::TextInput, "");
    let titles = rect(&harness, Role::Button, "Datum, aufsteigend sortiert");
    assert!(
        period.bottom() <= search.top() && filter.bottom() <= search.top(),
        "{period:?} {filter:?} {search:?}"
    );
    assert!(search.bottom() <= titles.top(), "{search:?} {titles:?}");
    assert!(period.right() <= filter.left(), "side by side in a wide window");
}

#[rstest::rstest]
#[case::narrow(vec2(700.0, 800.0), false)]
#[case::smallest(vec2(800.0, 500.0), true)]
fn the_controls_wrap_in_a_narrow_window(#[case] size: egui::Vec2, #[case] payment_beside_status: bool) {
    let (harness, _worker) = page_at("de", size, bookings());

    let period = rect(&harness, Role::Button, "Anstehend");
    let filter = rect(&harness, Role::ComboBox, FOUR);
    let payment = rect(&harness, Role::ComboBox, ANY);
    assert!(
        period.bottom() <= filter.top(),
        "the filter wraps below: {period:?} {filter:?}"
    );
    assert!(filter.right() <= size.x, "{filter:?}");
    assert!(payment.right() <= size.x, "{payment:?}");
    if payment_beside_status {
        assert!(
            filter.right() <= payment.left() && (payment.top() - filter.top()).abs() < 1.0,
            "the payment filter wraps with the status filter: {filter:?} {payment:?}"
        );
    } else {
        assert!(
            filter.bottom() <= payment.top(),
            "the payment filter wraps below the status filter: {filter:?} {payment:?}"
        );
    }
}

#[test]
fn the_table_has_its_seven_titles_and_starts_sorted_by_the_date_ascending() {
    let (harness, _worker) = page();

    let titles = [
        "Status",
        "Bezahlt",
        "Datum, aufsteigend sortiert",
        "Kunde",
        "Titel",
        "Personen",
        "Kalendereinträge",
    ];
    assert_eq!(shown(&harness, &titles), titles.map(String::from));
    let titles: Vec<f32> = [
        "Status",
        "Bezahlt",
        "Datum, aufsteigend sortiert",
        "Kunde",
        "Titel",
        "Personen",
        "Kalendereinträge",
    ]
    .iter()
    .map(|label| harness.get_by_role_and_label(Role::Button, label).rect().left())
    .collect();
    assert!(
        titles.windows(2).all(|pair| pair[0] < pair[1]),
        "left to right in the brief's order: {titles:?}"
    );
}

#[test]
fn upcoming_lists_today_and_later_nearest_first_with_rows_named_by_their_cells() {
    let (harness, _worker) = page();

    assert_eq!(rows(&harness), [HOCHZEIT, ANGEFRAGT, WEIHNACHT]);
}

#[test]
fn the_rows_are_english_in_english() {
    let (harness, _worker) = page_at("en", WIDE, bookings());

    let first =
        "Confirmed, Unpaid, Wed 16 Dec 2026, Anna Weber, Hochzeit, 4, Studio 1 10:00–12:00, Studio 2 14:00–15:00";
    let second = "Requested, Unpaid, Sun 20 Dec 2026, Bert Braun, No calendar entries yet";
    assert_eq!(shown(&harness, &[first, second]), [first, second]);
}

#[test]
fn switching_the_period_picks_the_bookings_and_sets_that_periods_order() {
    let (mut harness, _worker) = page();
    toggle_status(&mut harness, "Storniert");

    click(&mut harness, "Vergangen");
    assert_eq!(rows(&harness), [PORTRAETS, ALT], "newest first");
    assert!(has_text(&harness, "Datum, absteigend sortiert"));
    assert_eq!(selected(&harness, &["Anstehend", "Vergangen", "Alle"]), ["Vergangen"]);

    click(&mut harness, "Alle");
    assert_eq!(
        rows(&harness),
        [ALT, PORTRAETS, HOCHZEIT, ANGEFRAGT, WEIHNACHT],
        "oldest first"
    );
    assert!(has_text(&harness, "Datum, aufsteigend sortiert"));
}

#[test]
fn a_click_on_a_title_sorts_by_it_until_the_next_switch_of_the_period() {
    let (mut harness, _worker) = page();

    click(&mut harness, "Kunde");
    // Anna, Bert (the 20th), Bert (the 24th).
    assert_eq!(rows(&harness), [HOCHZEIT, ANGEFRAGT, WEIHNACHT], "customer ascending");
    click(&mut harness, "Kunde, aufsteigend sortiert");
    assert_eq!(rows(&harness), [ANGEFRAGT, WEIHNACHT, HOCHZEIT], "customer descending");
    click(&mut harness, "Status");
    // Requested, Confirmed, Editing.
    assert_eq!(rows(&harness), [ANGEFRAGT, HOCHZEIT, WEIHNACHT], "status ascending");

    click(&mut harness, "Vergangen");
    click(&mut harness, "Anstehend");
    assert_eq!(rows(&harness), [HOCHZEIT, ANGEFRAGT, WEIHNACHT]);
    assert!(
        has_text(&harness, "Datum, aufsteigend sortiert"),
        "the period's order again"
    );
}

#[test]
fn the_status_cell_is_an_icon_and_a_cancelled_rows_cells_are_all_weak() {
    let (mut harness, _worker) = page();
    toggle_status(&mut harness, "Storniert");
    click(&mut harness, "Vergangen");

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    let text = harness.ctx.global_style().visuals.widgets.inactive.text_color();
    let colour = |harness: &Harness<'static, OH3App>, shown: &str| {
        let found: Vec<egui::Color32> = oh3_ui::test_support::shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.text() == shown => {
                    Some(t.override_text_color.unwrap_or(t.fallback_color))
                }
                _ => None,
            })
            .collect();
        assert_eq!(found.len(), 1, "{shown:?} painted {found:?}");
        found[0]
    };
    let glyphs = |harness: &Harness<'static, OH3App>, glyph: &str| colour(harness, glyph);
    // The done booking is in the normal colour, the cancelled one in the weak colour, icon and every cell.
    assert_eq!(
        glyphs(&harness, oh3_ui::booking_status::glyph(Done)),
        text,
        "icon of the done one"
    );
    assert_eq!(
        glyphs(&harness, oh3_ui::booking_status::glyph(Cancelled)),
        weak,
        "icon of the cancelled one"
    );
    for shown in ["Sa., 5.12.2026", "Dora Gone (gelöscht)", "Alt"] {
        assert_eq!(colour(&harness, shown), weak, "{shown}");
    }
    for shown in ["Do., 10.12.2026", "Anna Weber", "Porträts"] {
        assert_eq!(colour(&harness, shown), text, "{shown}");
    }
}

#[test]
fn no_entries_is_said_in_the_weak_colour() {
    let (harness, _worker) = page();

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    let none: Vec<egui::Color32> = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) if t.galley.text() == "Noch keine Kalendereinträge" => {
                Some(t.override_text_color.unwrap_or(t.fallback_color))
            }
            _ => None,
        })
        .collect();
    assert_eq!(none, [weak]);
}

#[test]
fn a_booking_of_a_deleted_customer_names_them_so_and_one_of_an_unknown_customer_has_a_dash() {
    let mut list = bookings();
    list.push(booked(6, 9, date(2026, 12, 30), Confirmed, "", ""));
    let (mut harness, _worker) = page_at("de", WIDE, list);

    toggle_status(&mut harness, "Storniert");
    click(&mut harness, "Vergangen");
    assert_eq!(shown(&harness, &[ALT]), [ALT], "Dora, who was deleted");
    click(&mut harness, "Anstehend");

    let unknown = "Bestätigt, Nicht bezahlt, Mi., 30.12.2026, –, Noch keine Kalendereinträge";
    assert_eq!(shown(&harness, &[unknown]), [unknown]);
}

#[test]
fn the_pencil_and_the_trash_are_named_with_the_booking() {
    let (harness, _worker) = page();

    harness.get_by_role_and_label(
        Role::Button,
        "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 bearbeiten",
    );
    harness.get_by_role_and_label(
        Role::Button,
        "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 löschen",
    );
}

#[test]
fn the_pencil_and_the_trash_are_named_in_english_too() {
    let (harness, _worker) = page_at("en", WIDE, bookings());

    harness.get_by_role_and_label(Role::Button, "Edit booking of Anna Weber on Wednesday 16 December 2026");
    harness.get_by_role_and_label(
        Role::Button,
        "Delete booking of Anna Weber on Wednesday 16 December 2026",
    );
}

/// Which of the titles of the columns that can drop show, left to right.
fn shown_titles(harness: &Harness<'static, OH3App>) -> Vec<String> {
    shown(harness, &["Bezahlt", "Titel", "Personen", "Kalendereinträge"])
}

#[rstest::rstest]
#[case::wide(1280.0, &["Bezahlt", "Titel", "Personen", "Kalendereinträge"])]
#[case::without_people(1150.0, &["Bezahlt", "Titel", "Kalendereinträge"])]
#[case::without_the_title(1050.0, &["Bezahlt", "Kalendereinträge"])]
#[case::without_paid(950.0, &["Kalendereinträge"])]
#[case::without_the_entries(850.0, &[])]
fn a_narrow_window_drops_the_people_then_the_title_then_paid_and_the_entries_last(
    #[case] width: f32,
    #[case] expected: &[&str],
) {
    let (harness, _worker) = page_at("de", vec2(width, 800.0), bookings());

    assert_eq!(shown_titles(&harness), expected, "{width} wide");
    harness.get_by_role_and_label(Role::Button, "Status");
    harness.get_by_role_and_label(Role::Button, "Kunde");
}

#[test]
fn the_people_and_the_entries_of_a_cancelled_row_are_weak_too() {
    let cancelled = with_entry(booked(1, 1, date(2026, 12, 20), Cancelled, "Abgesagt", "7"), 1, 9, 10);
    let (mut harness, _worker) = page_at("de", WIDE, vec![cancelled]);
    toggle_status(&mut harness, "Storniert");

    let weak = harness.ctx.global_style().visuals.weak_text_color();
    for shown in ["7", "Studio 1 09:00–10:00"] {
        let found: Vec<egui::Color32> = oh3_ui::test_support::shapes(&harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) if t.galley.text() == shown => {
                    Some(t.override_text_color.unwrap_or(t.fallback_color))
                }
                _ => None,
            })
            .collect();
        assert_eq!(found, [weak], "{shown:?}");
    }
}
