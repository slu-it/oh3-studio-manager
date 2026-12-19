//! The booking's entries as chips, and the buttons after them.

use super::*;
use crate::test_support::{flip_chips, shown_studios};
use oh3_core::CalendarMode;
use oh3_ui::studio_colors;
use oh3_ui::test_support::{filled_circles, focused_name};

const MORNING: &str = "09:00–10:00 B";
const NOON: &str = "12:00–13:30 A, Event";
const EVENING: &str = "18:00–20:00 A";
const NONE: &str = "Noch keine Kalendereinträge";
const NEW: &str = "Neuer Eintrag";
const SHOW: &str = "Im Kalender zeigen";

/// Three entries of booking 1, not in the order of their start; the second one has a type.
fn three() -> Vec<CalendarEntry> {
    vec![
        own(entry(1, 1, "18:00", "20:00", "Feier", None)),
        own(entry(2, 1, "12:00", "13:30", "Empfang", Some(1))),
        own(entry(3, 2, "09:00", "10:00", "", None)),
    ]
}

/// The names of the chips, top to bottom and left to right.
fn chips(harness: &Harness<'static, OH3App>) -> Vec<String> {
    let mut found: Vec<(Rect, String)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| Some((node.rect(), node.accesskit_node().label()?)))
        // A block's name has the studio after a comma.
        .filter(|(_, name)| name.contains('–') && !name.contains(", A") && !name.contains(", B"))
        .collect();
    found.sort_by(|(a, _), (b, _)| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
    found.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn the_entries_are_chips_by_start_with_time_studio_type_and_the_studios_dot() {
    let (harness, _worker) = showing(hochzeit(), three(), three());

    assert_eq!(chips(&harness), [MORNING, NOON, EVENING]);
    let dark = harness.ctx.global_style().visuals.dark_mode;
    for (name, color) in [(MORNING, StudioColor::Orange), (NOON, StudioColor::Blue)] {
        let chip = button(&harness, name);
        let dots = filled_circles(&harness, studio_colors::fill(color, dark));
        assert_eq!(
            dots.iter().filter(|(centre, _)| chip.contains(*centre)).count(),
            1,
            "{name}"
        );
        assert!(
            chip.height() >= 44.0 && chip.top() >= rect(&harness, "4 Personen").bottom(),
            "{chip:?}"
        );
    }
    assert!(!has_text(&harness, NONE));
}

#[test]
fn a_chip_is_a_pill_with_the_dot_and_the_text_in_the_middle_of_its_height() {
    let (harness, _worker) = showing(hochzeit(), vec![], vec![three().remove(2)]);

    let chip = button(&harness, MORNING);
    let visuals = harness.ctx.global_style().visuals.clone();
    let orange = studio_colors::fill(StudioColor::Orange, visuals.dark_mode);
    let dots = filled_circles(&harness, orange);
    let (dot, _) = dots
        .into_iter()
        .find(|(centre, _)| chip.contains(*centre))
        .expect("no dot");
    // 14 of padding, the dot of 10, 8 to the text, the text, 14 of padding.
    assert!(
        (dot.x - chip.left() - 19.0).abs() < 0.5 && (dot.y - chip.center().y).abs() < 0.5,
        "{dot:?} {chip:?}"
    );
    let mut texts = Vec::new();
    let mut outlines = Vec::new();
    for shape in oh3_ui::test_support::shapes(&harness) {
        match shape {
            egui::Shape::Text(shape) if shape.galley.text() == MORNING => {
                texts.push(shape.galley.rect.translate(shape.pos.to_vec2()));
            }
            egui::Shape::Rect(shape) if shape.rect == chip => outlines.push(shape.corner_radius),
            _ => {}
        }
    }
    let [text] = texts[..] else { panic!("{texts:?}") };
    assert!((text.left() - chip.left() - 32.0).abs() < 0.5, "{text:?} {chip:?}");
    assert!((chip.right() - text.right() - 14.0).abs() < 0.5, "{text:?} {chip:?}");
    assert!((text.center().y - chip.center().y).abs() < 0.5, "{text:?} {chip:?}");
    assert_eq!(outlines, [egui::CornerRadius::same(22)]);
}

#[rstest]
#[case::confirmed(Confirmed)]
#[case::cancelled(Cancelled)]
fn a_chip_opens_the_sheet_of_its_entry(#[case] status: BookingStatus) {
    let mut booking = hochzeit();
    booking.booking.status = status;
    let entries = if status == Cancelled { vec![] } else { three() };
    let (mut harness, _worker) = showing(booking, entries, three());

    click(&mut harness, NOON);

    assert!(has_text(&harness, "Kalendereintrag bearbeiten"));
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").value();
    assert_eq!(title.as_deref(), Some("Empfang"));
}

#[rstest]
#[case::german("de", NONE)]
#[case::english("en", "No calendar entries yet")]
fn without_entries_the_row_says_so(#[case] locale: &str, #[case] none: &str) {
    let (harness, _worker) = page_at(locale, SIZE, hochzeit());

    assert!(has_text(&harness, none));
}

#[test]
fn while_the_entries_are_still_to_come_the_row_does_not_say_that_there_are_none() {
    let (harness, _worker) = page_at("de", SIZE, with_entry(hochzeit(), 1, 10, 12));

    assert_eq!(chips(&harness), [""; 0]);
    assert!(!has_text(&harness, NONE));
}

/// The booking moved to Friday, but the list of its entries could not be read since: it has them on the day before.
#[test]
fn an_entry_on_another_day_than_the_bookings_is_old_and_no_chip() {
    let mut old = own(entry(1, 1, "10:00", "12:00", "", None));
    old.time = oh3_core::moved_to_day(&old.time, date(2026, 12, 17)).unwrap();

    let (harness, _worker) = showing(with_entry(hochzeit(), 1, 10, 12), vec![], vec![old]);

    assert_eq!(chips(&harness), [""; 0]);
}

#[test]
fn the_focus_stays_with_the_entry_when_another_one_comes_before_it() {
    let (mut harness, worker) = showing(hochzeit(), vec![], three()[..2].to_vec());
    harness.get_by_role_and_label(Role::Button, NOON).focus();
    harness.run();

    worker.emit(StoreEvent::BookingEntries(booking_id(1), three()));
    harness.run();

    assert_eq!(chips(&harness), [MORNING, NOON, EVENING]);
    assert_eq!(focused_name(&harness).as_deref(), Some(NOON));
}

#[test]
fn a_long_studio_name_is_cut_to_the_row() {
    let (mut harness, worker) = showing(hochzeit(), vec![], three());
    harness.set_size(vec2(800.0, 500.0));
    let name = "Das große Studio im Hinterhof mit den hohen Fenstern und der Hohlkehle";
    worker.emit(StoreEvent::Studios(vec![coloured(1, name, StudioColor::Blue)]));
    harness.run();

    let chip = button(&harness, &format!("12:00–13:30 {name}, Event"));
    assert!(chip.right() <= 800.0 - 24.0 && chip.height() < 45.0, "{chip:?}");
    // Studio B is gone from the list.
    assert!(
        chips(&harness).contains(&"09:00–10:00 –".to_owned()),
        "{:?}",
        chips(&harness)
    );
}

#[test]
fn thirty_entries_wrap_and_the_page_scrolls_to_the_day_view() {
    let many: Vec<CalendarEntry> = (0..30u8)
        .map(|n| {
            let minute = |quarters: u8| format!("{:02}:{:02}", 8 + quarters / 4, quarters % 4 * 15);
            own(entry(
                u128::from(n) + 1,
                1 + u128::from(n % 2),
                &minute(n),
                &minute(n + 1),
                "",
                None,
            ))
        })
        .collect();
    let (mut harness, _worker) = showing(hochzeit(), many.clone(), many);
    assert_eq!(chips(&harness).len(), 30);
    let row = harness
        .get_all_by_label_contains("–")
        .map(|node| node.rect().right())
        .fold(0.0, f32::max);
    assert!(row <= SIZE.x - 24.0, "{row}");
    let top = rect(&harness, "A").top();
    assert!(top > SIZE.y - 300.0, "setup: the day view fits, {top}");

    let title = rect(&harness, "Hochzeit").center();
    wheel(&mut harness, title, 2000.0);

    let shown = rect(&harness, "A").top();
    assert!((shown - (BOTTOM - 300.0)).abs() < 1.0, "{shown}");
}

/// The value of the dropdown `label` in the open sheet.
fn combo(harness: &Harness<'static, OH3App>, label: &str) -> Option<String> {
    harness.get_by_role_and_label(Role::ComboBox, label).value()
}

#[test]
fn new_entry_opens_a_sheet_for_the_booking_on_its_day() {
    let (mut harness, _worker) = page_at("de", SIZE, hochzeit());

    click(&mut harness, NEW);

    assert_eq!(
        combo(&harness, "Buchung").as_deref(),
        Some("Bestätigt, Hochzeit, Anna Weber, 4 Personen")
    );
    assert_eq!(combo(&harness, "Beginn").as_deref(), Some("10:00"));
    let date = harness.get_by_role_and_label(Role::Button, "Datum, Freitag, 18. Dezember 2026");
    assert!(date.accesskit_node().is_disabled());
}

#[test]
fn without_studios_there_is_no_new_entry() {
    let (mut harness, worker) = page_at("de", SIZE, hochzeit());
    let disabled = |harness: &Harness<'static, OH3App>| {
        harness
            .get_by_role_and_label(Role::Button, NEW)
            .accesskit_node()
            .is_disabled()
    };
    assert!(!disabled(&harness));

    worker.emit(StoreEvent::Studios(Vec::new()));
    harness.run();

    assert!(disabled(&harness));
}

#[rstest]
#[case::from_the_day("Tag")]
#[case::from_the_week("Woche")]
#[case::from_the_month("Monat")]
fn show_in_calendar_opens_the_overviews_day_on_the_bookings_date(#[case] mode: &str) {
    let (mut harness, _worker) = app("de", SIZE, vec![hochzeit()]);
    click(&mut harness, mode);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    click(&mut harness, SHOW);

    assert_eq!(heading(&harness), "Übersicht");
    assert!(has_text(&harness, "Freitag, 18. Dezember 2026"));
    // As if the user had clicked it there: it stays so, and the studio pages follow the date.
    click_sidebar(&mut harness, "Buchungen");
    click_sidebar(&mut harness, "Übersicht");
    let state = harness.state();
    assert_eq!(
        (state.calendar().mode(), state.calendar().date()),
        (CalendarMode::Day, FRIDAY)
    );
    assert_eq!(state.studio_calendar().date(), FRIDAY);
}

#[test]
fn the_buttons_follow_the_chips_in_the_row() {
    let (harness, _worker) = showing(hochzeit(), vec![], vec![three().remove(2)]);

    let (chip, new, show) = (button(&harness, MORNING), button(&harness, NEW), button(&harness, SHOW));
    assert!(
        chip.right() < new.left() && new.right() < show.left(),
        "{chip:?} {new:?} {show:?}"
    );
    assert!((chip.center().y - new.center().y).abs() < 1.0 && (chip.center().y - show.center().y).abs() < 1.0);
}

#[rstest]
#[case::the_bookings_studio_was_hidden(&["A", "B"], &["A"])]
#[case::only_another_was(&["B"], &["A"])]
#[case::none_was(&[], &["A", "B"])]
fn show_in_calendar_shows_the_studios_of_the_bookings_entries_again_and_no_other(
    #[case] hidden: &[&str],
    #[case] shown: &[&str],
) {
    let booking = with_entry(with_entry(hochzeit(), 1, 10, 12), 1, 14, 15);
    let (mut harness, _worker) = app("de", SIZE, vec![booking]);
    flip_chips(&mut harness, hidden);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    click(&mut harness, SHOW);

    assert_eq!(heading(&harness), "Übersicht");
    assert_eq!(shown_studios(&harness), shown);
}

#[test]
fn show_in_calendar_shows_every_studio_of_the_booking() {
    let booking = with_entry(with_entry(hochzeit(), 1, 10, 12), 2, 14, 15);
    let (mut harness, _worker) = app("de", SIZE, vec![booking]);
    flip_chips(&mut harness, &["A", "B"]);
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();

    click(&mut harness, SHOW);

    assert_eq!(shown_studios(&harness), ["A", "B"]);
}
