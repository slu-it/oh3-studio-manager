//! The toolbar: its buttons as touch targets in one row, in every mode, and wrapping when narrow.

use super::*;
use oh3_ui::format;

/// The toolbar's buttons in German, in their order.
pub(super) const TOOLBAR: [&str; 9] = [
    "Heute",
    "Zurück",
    "Weiter",
    "Tag",
    "Woche",
    "Monat",
    "Verkleinern",
    "Vergrößern",
    "Neuer Eintrag",
];

/// The toolbar's buttons in English, in their order.
const TOOLBAR_EN: [&str; 9] = [
    "Today",
    "Previous",
    "Next",
    "Day",
    "Week",
    "Month",
    "Zoom out",
    "Zoom in",
    "New entry",
];

#[test]
fn the_toolbar_shows_its_buttons_as_touch_targets_in_one_row_and_the_range() {
    let harness = Fixture::new().harness("de");

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();

    for (label, rect) in TOOLBAR.iter().zip(&rects) {
        assert!(rect.width() >= 44.0 && rect.height() >= 44.0, "{label}: {rect:?}");
        assert!(
            (rect.center().y - rects[0].center().y).abs() < 1.0,
            "{label} not in the row: {rect:?}"
        );
    }
    for pair in rects.windows(2) {
        assert!(pair[0].right() <= pair[1].left(), "{rects:?}");
    }
    // The label sits between the mode control and the zoom group.
    assert!(
        rects[5].right() < range.left() && range.right() < rects[6].left(),
        "{range:?}"
    );
    // Back and forward sit closer together than the other controls, as a pair.
    assert!(
        (rects[2].left() - rects[1].right() - toolbar::ARROW_GAP).abs() < 0.5,
        "{rects:?}"
    );
    // New entry sits at the right end.
    assert!(SIZE.x - rects[8].right() < 20.0, "{:?}", rects[8]);
}

/// Width of the content area in the window's default size: 1200 less the sidebar and the page's margins, plus the 8-pt
/// margin of the test harness on each side.
const DEFAULT_CONTENT: f32 = 1200.0 - oh3_ui::style::SIDEBAR_WIDTH - 48.0 + 16.0;

// The longest labels of each mode: the longest weekday in the longest month on a two-digit day; the week across the
// year end; the German week between two long short-month names (Sept.); the longest month name.
#[rstest::rstest]
#[case::german_day("de", CalendarMode::Day, date(2027, 9, 30))]
#[case::english_day("en", CalendarMode::Day, date(2027, 9, 29))]
#[case::german_week_across_the_year("de", CalendarMode::Week, date(2026, 12, 28))]
#[case::english_week_across_the_year("en", CalendarMode::Week, date(2026, 12, 28))]
#[case::german_week_between_sept_and_okt("de", CalendarMode::Week, date(2027, 9, 27))]
#[case::german_month("de", CalendarMode::Month, date(2027, 9, 29))]
#[case::english_month("en", CalendarMode::Month, date(2027, 9, 29))]
fn the_toolbar_fits_one_row_in_the_default_window_with_the_longest_label(
    #[case] locale: &str,
    #[case] mode: CalendarMode,
    #[case] day: Date,
    #[values(1.0, 1.5, 2.0)] pixels_per_point: f32,
) {
    rust_i18n::set_locale(locale);
    let mut fixture = Fixture::new();
    fixture.state = State::new(mode, HourSpan::default(), MonthWeeks::default(), day);
    let label = format::range_label(CalendarView::new(mode, day));
    let mut harness = Harness::builder()
        .with_size(vec2(DEFAULT_CONTENT, 700.0))
        .with_pixels_per_point(pixels_per_point)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    entry_types: &fixture.types,
                    entries: &fixture.entries,
                    directory: &oh3_ui::directory::Directory::default(),
                    hidden: None,
                    booking: None,
                    people_working: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            fixture,
        );
    harness.run();

    let buttons = if locale == "de" { TOOLBAR } else { TOOLBAR_EN };
    // The label counts as well: it is in the row, not wrapped below it.
    let mut rows: Vec<f32> = buttons
        .map(|button| rect_of(&harness, Role::Button, button).center().y)
        .into();
    rows.push(harness.get_by_label(&label).rect().center().y);

    assert!(rows.iter().all(|y| (y - rows[0]).abs() < 1.0), "{label}: {rows:?}");
    for mode_label in if locale == "de" {
        ["Tag", "Woche", "Monat"]
    } else {
        ["Day", "Week", "Month"]
    } {
        assert_eq!(
            elided(&harness, mode_label),
            [false],
            "the mode's label {mode_label} is cut"
        );
    }
}

#[test]
fn the_toolbar_wraps_when_narrow_and_keeps_every_button() {
    rust_i18n::set_locale("de");
    let mut harness = Harness::builder()
        .with_size(vec2(500.0, 700.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let data = CalendarData {
                    studios: &fixture.studios,
                    entry_types: &fixture.types,
                    entries: &fixture.entries,
                    directory: &oh3_ui::directory::Directory::default(),
                    hidden: None,
                    booking: None,
                    people_working: None,
                };
                show(ui, &mut fixture.state, fixture.scope, &data, fixture.now, true);
            },
            Fixture::new(),
        );
    harness.run();

    let rects: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();

    for rect in &rects {
        assert!(rect.right() <= 500.0, "{rect:?}");
    }
    // The mode control no longer fits beside Today and the arrows; New entry stays in the first row.
    assert!(rects[3].top() > rects[0].bottom(), "no second row: {rects:?}");
    assert!((rects[8].center().y - rects[0].center().y).abs() < 1.0, "{rects:?}");
}

/// The toolbar in `locale` showing `day` in `mode`, in a window `width` wide.
fn toolbar_at(locale: &str, mode: CalendarMode, day: Date, width: f32) -> Harness<'static, Fixture> {
    let mut fixture = Fixture::new();
    fixture.state = State::new(mode, HourSpan::default(), MonthWeeks::default(), day);
    fixture.harness_sized(locale, vec2(width, 700.0))
}

fn buttons_of(locale: &str) -> [&'static str; 9] {
    if locale == "de" { TOOLBAR } else { TOOLBAR_EN }
}

fn button_rects(harness: &Harness<'static, Fixture>, locale: &str) -> Vec<Rect> {
    buttons_of(locale)
        .map(|label| rect_of(harness, Role::Button, label))
        .into()
}

/// The range label's rect for `day` in `mode`.
fn label_of(harness: &Harness<'static, Fixture>, mode: CalendarMode, day: Date) -> Rect {
    let label = format::range_label(CalendarView::new(mode, day));
    rect_of(harness, Role::Button, &label)
}

/// The shortest and the longest label of each mode.
const LABEL_DAYS: [(CalendarMode, Date); 6] = [
    (CalendarMode::Day, date(2027, 1, 4)),
    (CalendarMode::Day, date(2027, 9, 30)),
    (CalendarMode::Week, date(2027, 3, 1)),
    (CalendarMode::Week, date(2026, 12, 28)),
    (CalendarMode::Month, date(2027, 5, 10)),
    (CalendarMode::Month, date(2027, 9, 29)),
];

#[rstest::rstest]
fn no_button_moves_with_the_mode_or_the_label(
    #[values("de", "en")] locale: &str,
    #[values(DEFAULT_CONTENT, 500.0)] width: f32,
) {
    let mut seen: Vec<Vec<Rect>> = Vec::new();
    for (mode, day) in LABEL_DAYS {
        let harness = toolbar_at(locale, mode, day, width);
        seen.push(button_rects(&harness, locale));
    }

    for rects in &seen[1..] {
        for (label, (now, first)) in buttons_of(locale).iter().zip(rects.iter().zip(&seen[0])) {
            assert!(
                (now.min - first.min).abs().max_elem() < 0.01 && (now.size() - first.size()).abs().max_elem() < 0.01,
                "{label} moved: {now:?} against {first:?}"
            );
        }
    }
}

#[rstest::rstest]
fn the_label_is_centred_in_the_gap_between_the_groups(
    #[values("de", "en")] locale: &str,
    #[values(0, 1, 2, 3, 4, 5)] index: usize,
) {
    let (mode, day) = LABEL_DAYS[index];
    let harness = toolbar_at(locale, mode, day, DEFAULT_CONTENT);

    let rects = button_rects(&harness, locale);
    let label = label_of(&harness, mode, day);

    let middle = f32::midpoint(rects[5].right(), rects[6].left());
    assert!(
        (label.center().x - middle).abs() < 0.5,
        "{label:?} not in the middle {middle}"
    );
    assert!(
        (label.center().y - rects[0].center().y).abs() < 0.5,
        "{label:?} not in the row"
    );
    assert!(
        label.left() > rects[5].right() && label.right() < rects[6].left(),
        "{label:?}"
    );
}

#[rstest::rstest]
fn the_groups_sit_at_the_edges_of_the_content(#[values("de", "en")] locale: &str) {
    let harness = toolbar_at(locale, CalendarMode::Week, TODAY, DEFAULT_CONTENT);

    let rects = button_rects(&harness, locale);

    // The harness keeps an 8-pt margin.
    assert!((rects[0].left() - 8.0).abs() < 0.5, "{:?}", rects[0]);
    assert!((DEFAULT_CONTENT - 8.0 - rects[8].right()).abs() < 0.5, "{:?}", rects[8]);
}

#[test]
fn the_label_room_holds_every_label_of_two_years_in_both_languages_and_no_more_than_needed() {
    let mut widest = 0.0f32;
    for locale in ["de", "en"] {
        rust_i18n::set_locale(locale);
        // The last frame's measure counts: the fonts of the first frames are not the final ones.
        let mut here = 0.0f32;
        let mut harness = Harness::builder()
            .with_context_setup(oh3_ui::style::apply)
            .build_ui(|ui| {
                here = 0.0;
                let mut day = date(2027, 1, 1);
                while day < date(2029, 1, 1) {
                    for mode in [CalendarMode::Day, CalendarMode::Week, CalendarMode::Month] {
                        let label = format::range_label(CalendarView::new(mode, day));
                        here = here.max(toolbar::label_width(ui, &label));
                    }
                    day = day.tomorrow().unwrap();
                }
            });
        harness.run();
        drop(harness);
        widest = widest.max(here);
    }

    assert!(
        widest <= toolbar::LABEL_ROOM,
        "{widest} does not fit {}",
        toolbar::LABEL_ROOM
    );
    assert!(
        widest > toolbar::LABEL_ROOM - 10.0,
        "{widest}: the room is rounder than needed"
    );
}

/// The width of the window (with the harness's margins) at which the label has exactly the room it needs, from the
/// groups' own widths.
fn limit_width(harness: &Harness<'static, Fixture>, locale: &str) -> f32 {
    let rects = button_rects(harness, locale);
    let left = rects[5].right() - rects[0].left();
    let right = rects[8].right() - rects[6].left();
    left + right + toolbar::LABEL_ROOM + 2.0 * 6.0 + 16.0
}

#[rstest::rstest]
fn a_narrow_toolbar_puts_the_label_in_a_row_of_its_own_centred_and_moves_no_button(#[values("de", "en")] locale: &str) {
    let width = 500.0;
    let mut first: Option<Vec<Rect>> = None;
    for (mode, day) in LABEL_DAYS {
        let harness = toolbar_at(locale, mode, day, width);
        let rects = button_rects(&harness, locale);
        let label = label_of(&harness, mode, day);

        let lowest = rects.iter().map(Rect::bottom).fold(f32::MIN, f32::max);
        assert!(label.top() >= lowest, "{label:?} not below the buttons ({lowest})");
        assert!((label.center().x - width / 2.0).abs() < 0.5, "{label:?} not centred");
        assert!(
            (rects[8].right() - (width - 8.0)).abs() < 0.5,
            "New entry not at the right: {:?}",
            rects[8]
        );
        if let Some(first) = &first {
            assert_eq!(&rects, first, "a button moved in {mode:?}");
        }
        first = Some(rects);
    }
}

#[rstest::rstest]
fn the_label_leaves_the_row_exactly_below_the_room_it_needs(#[values("de", "en")] locale: &str) {
    let limit = limit_width(&toolbar_at(locale, CalendarMode::Week, TODAY, DEFAULT_CONTENT), locale);

    for (width, in_the_row) in [(limit - 1.0, false), (limit + 1.0, true)] {
        let harness = toolbar_at(locale, CalendarMode::Month, date(2027, 9, 29), width);
        let rects = button_rects(&harness, locale);
        let label = label_of(&harness, CalendarMode::Month, date(2027, 9, 29));
        let lowest = rects.iter().map(Rect::bottom).fold(f32::MIN, f32::max);
        assert_eq!(label.top() < lowest, in_the_row, "width {width}: {label:?} {rects:?}");
    }
}

#[rstest::rstest]
fn the_tab_order_follows_the_picture(#[values("de", "en")] locale: &str) {
    let mut harness = toolbar_at(locale, CalendarMode::Week, TODAY, DEFAULT_CONTENT);
    let label = format::range_label(CalendarView::new(CalendarMode::Week, TODAY));
    let buttons = buttons_of(locale);
    let expected = [
        buttons[0], buttons[1], buttons[2], buttons[3], buttons[4], buttons[5], &label, buttons[6], buttons[7],
        buttons[8],
    ];

    let mut order = Vec::new();
    for _ in 0..expected.len() {
        harness.key_press(egui::Key::Tab);
        harness.run();
        let focused: Vec<String> = harness
            .get_all_by_role(Role::Button)
            .filter(|node| node.accesskit_node().is_focused())
            .map(|node| node.accesskit_node().label().unwrap_or_default())
            .collect();
        order.extend(focused);
    }

    assert_eq!(order, expected);
}

/// The width of the label `text` as the toolbar measures it (the last frame's, when the fonts are final).
fn measured(locale: &str, text: &str) -> f32 {
    rust_i18n::set_locale(locale);
    let mut width = 0.0;
    let mut harness = Harness::builder()
        .with_context_setup(oh3_ui::style::apply)
        .build_ui(|ui| width = toolbar::label_width(ui, text));
    harness.run();
    drop(harness);
    width
}

#[rstest::rstest]
fn the_label_button_is_its_text_and_8_points_either_side_wide(#[values("de", "en")] locale: &str) {
    let (mode, day) = LABEL_DAYS[1];
    let harness = toolbar_at(locale, mode, day, DEFAULT_CONTENT);

    let label = label_of(&harness, mode, day);

    let text = measured(locale, &format::range_label(CalendarView::new(mode, day)));
    assert!(
        (label.width() - (text + 16.0)).abs() < 0.5,
        "{label:?} for a text of {text}"
    );
}

#[rstest::rstest]
fn the_left_group_wraps_when_it_has_less_than_its_width_beside_the_right_group(#[values("de", "en")] locale: &str) {
    let wide = toolbar_at(locale, CalendarMode::Week, TODAY, DEFAULT_CONTENT);
    let rects = button_rects(&wide, locale);
    let left = rects[5].right() - rects[0].left();
    let right = rects[8].right() - rects[6].left();
    // The harness keeps 8 pt either side; 6 pt separate the groups.
    let just_enough = left + 6.0 + right + 16.0;

    for (width, wrapped) in [(just_enough - 1.0, true), (just_enough + 1.0, false)] {
        let harness = toolbar_at(locale, CalendarMode::Week, TODAY, width);
        let rects = button_rects(&harness, locale);
        assert_eq!(rects[5].top() > rects[0].bottom(), wrapped, "width {width}: {rects:?}");
    }
}
