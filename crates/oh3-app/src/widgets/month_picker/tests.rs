//! View tests of the month picker widget: the grid of a month, its marks, the arrows and what a pick returns.

use super::*;
use crate::test_support::shapes;
use egui::Color32;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;

const TODAY: Date = date(2026, 12, 14);

/// What the picker was given and returned.
struct Fixture {
    shown: Date,
    selected: Date,
    picked: Vec<Date>,
    /// The space the picker took and the height of the small text its weekday row is made of.
    used: Rect,
    small: f32,
    spacing: f32,
}

fn harness(locale: &str, selected: Date) -> Harness<'static, Fixture> {
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale(locale);
    let fixture = Fixture {
        shown: selected.first_of_month(),
        selected,
        picked: Vec::new(),
        used: Rect::NOTHING,
        small: 0.0,
        spacing: 0.0,
    };
    let mut harness = Harness::builder()
        .with_size(vec2(400.0, 500.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let picked = show(ui, &mut fixture.shown, fixture.selected, TODAY);
                fixture.picked.extend(picked);
                fixture.used = ui.min_rect();
                fixture.small = ui.text_style_height(&TextStyle::Small);
                fixture.spacing = ui.spacing().item_spacing.y;
            },
            fixture,
        );
    harness.run();
    harness
}

fn day_buttons(harness: &Harness<'static, Fixture>) -> Vec<(String, Rect)> {
    let mut found: Vec<(String, Rect)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label().map(|label| (label, node.rect())))
        .filter(|(label, _)| !label.contains("Monat"))
        .collect();
    found.sort_by(|(_, a), (_, b)| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
    found
}

/// The colour the text `text` was painted in at `at` (the day number centred in its button).
fn painted_at(harness: &Harness<'static, Fixture>, text: &str, at: egui::Pos2) -> Color32 {
    let found: Vec<Color32> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let rect = shape.galley.rect.translate(shape.pos.to_vec2());
                rect.contains(at)
                    .then(|| shape.override_text_color.unwrap_or(shape.fallback_color))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text} at {at:?}: {found:?}");
    found[0]
}

#[test]
fn december_2026_is_six_weeks_from_monday_30_november_to_sunday_10_january() {
    let harness = harness("de", TODAY);

    let days = day_buttons(&harness);

    assert_eq!(days.len(), 42);
    assert_eq!(days[0].0, "Montag, 30. November 2026");
    assert_eq!(days[1].0, "Dienstag, 1. Dezember 2026");
    assert_eq!(days[14].0, "Montag, 14. Dezember 2026");
    assert_eq!(days[41].0, "Sonntag, 10. Januar 2027");
    let (first, second_row) = (days[0].1, days[7].1);
    assert!(first.top() < second_row.top(), "rows run downwards");
    assert!(
        days.iter()
            .all(|(_, rect)| rect.width() >= 44.0 && rect.height() >= 44.0),
        "touch size"
    );
}

#[test]
fn the_header_names_the_month_and_the_weekday_row_runs_monday_to_sunday() {
    let harness = harness("de", TODAY);

    harness.get_by_label("Dezember 2026");
    let weekdays: Vec<f32> = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"]
        .map(|name| harness.get_by_label(name).rect().center().x)
        .into();
    assert!(weekdays.windows(2).all(|pair| pair[0] < pair[1]), "{weekdays:?}");
    let monday_column = day_buttons(&harness)[0].1.center().x;
    assert!((weekdays[0] - monday_column).abs() < 1.0, "Mo above the Monday column");
}

#[test]
fn the_names_are_english_in_english() {
    let harness = harness("en", TODAY);

    harness.get_by_label("December 2026");
    harness.get_by_label("Mon");
    harness.get_by_role_and_label(Role::Button, "Previous month");
    harness.get_by_role_and_label(Role::Button, "Next month");
    harness.get_by_role_and_label(Role::Button, "Tuesday 1 December 2026");
}

#[test]
fn days_of_other_months_are_weak_and_the_months_own_days_are_normal() {
    let harness = harness("de", date(2026, 12, 20));
    let visuals = harness.ctx.global_style().visuals.clone();
    let days = day_buttons(&harness);

    let november = painted_at(&harness, "30", days[0].1.center());
    let december = painted_at(&harness, "1", days[1].1.center());
    let january = painted_at(&harness, "10", days[41].1.center());

    assert_eq!(november, visuals.weak_text_color());
    assert_eq!(january, visuals.weak_text_color());
    assert_eq!(december, visuals.text_color());
}

#[test]
fn today_has_a_ring_and_the_selected_day_a_filled_circle() {
    let harness = harness("de", date(2026, 12, 20));
    let visuals = harness.ctx.global_style().visuals.clone();
    let days = day_buttons(&harness);
    let (today, selected) = (days[14].1.center(), days[20].1.center());

    let rings: Vec<egui::Pos2> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Circle(circle) if circle.fill == Color32::TRANSPARENT && circle.stroke.width > 0.0 => {
                Some(circle.center)
            }
            _ => None,
        })
        .collect();
    let filled = crate::test_support::filled_circles(&harness, visuals.selection.bg_fill);

    assert_eq!(rings, [today]);
    assert_eq!(filled.iter().map(|(centre, _)| *centre).collect::<Vec<_>>(), [selected]);
    assert_eq!(painted_at(&harness, "20", selected), visuals.selection.stroke.color);
}

#[test]
fn the_arrows_move_the_shown_month_and_the_grid_follows() {
    let mut harness = harness("de", TODAY);

    harness.get_by_role_and_label(Role::Button, "Nächster Monat").click();
    harness.run();

    harness.get_by_label("Januar 2027");
    assert_eq!(day_buttons(&harness)[0].0, "Montag, 28. Dezember 2026");

    harness.get_by_role_and_label(Role::Button, "Vorheriger Monat").click();
    harness.get_by_role_and_label(Role::Button, "Vorheriger Monat").click();
    harness.run();

    harness.get_by_label("November 2026");
    assert_eq!(day_buttons(&harness)[0].0, "Montag, 26. Oktober 2026");
    assert_eq!(harness.state().picked, Vec::<Date>::new());
}

#[test]
fn clicking_a_day_returns_that_date_also_from_another_month() {
    let mut harness = harness("de", TODAY);

    harness
        .get_by_role_and_label(Role::Button, "Mittwoch, 16. Dezember 2026")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Montag, 30. November 2026")
        .click();
    harness.run();

    assert_eq!(harness.state().picked, [date(2026, 12, 16), date(2026, 11, 30)]);
}

#[test]
fn a_frame_without_a_click_returns_nothing() {
    let harness = harness("de", TODAY);

    assert_eq!(harness.state().picked, Vec::<Date>::new());
}

#[test]
fn the_selected_day_reports_itself_selected_and_no_other_does() {
    let harness = harness("de", date(2026, 12, 20));

    let selected: Vec<String> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .filter_map(|node| node.accesskit_node().label())
        .collect();

    assert_eq!(selected, ["Sonntag, 20. Dezember 2026"]);
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::False)
    );
}

#[test]
fn the_days_lie_two_points_apart_and_the_arrows_sit_on_the_outer_columns() {
    let harness = harness("de", TODAY);
    let days = day_buttons(&harness);
    let previous = harness.get_by_role_and_label(Role::Button, "Vorheriger Monat").rect();
    let next = harness.get_by_role_and_label(Role::Button, "Nächster Monat").rect();

    for index in 0..41 {
        let (this, after) = (days[index].1, days[index + 1].1);
        if index % 7 != 6 {
            assert_eq!(after.left() - this.right(), 2.0, "right of day {index}");
        }
        if index + 7 < 42 {
            assert_eq!(days[index + 7].1.top() - this.bottom(), 2.0, "below day {index}");
        }
    }
    assert_eq!(previous.left(), days[0].1.left());
    assert_eq!(next.right(), days[6].1.right());
    assert_eq!(days[6].1.right() - days[0].1.left(), WIDTH);
}

#[test]
fn the_weekday_names_are_centred_on_their_columns_in_a_row_of_the_small_text_and_a_gap() {
    let harness = harness("de", TODAY);
    let days = day_buttons(&harness);
    let next = harness.get_by_role_and_label(Role::Button, "Nächster Monat").rect();

    for (column, name) in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].into_iter().enumerate() {
        let label = harness.get_by_label(name).rect();
        assert!((label.center().x - days[column].1.center().x).abs() < 1.0, "{name}");
    }
    let (small, spacing) = (harness.state().small, harness.state().spacing);
    assert_eq!(days[0].1.top() - next.bottom(), spacing + small + GAP + spacing);
}

#[test]
fn the_picker_is_as_wide_as_its_week_rows_and_ends_with_the_last_day() {
    let harness = harness("de", TODAY);
    let days = day_buttons(&harness);

    let used = harness.state().used;

    assert_eq!(used.width(), WIDTH);
    assert_eq!(used.bottom(), days[41].1.bottom());
}

#[test]
fn the_marks_are_36_points_wide_and_a_hover_marks_only_a_day_that_is_not_selected() {
    let mut harness = harness("de", date(2026, 12, 20));
    let visuals = harness.ctx.global_style().visuals.clone();
    let days = day_buttons(&harness);
    let hover_fill = visuals.widgets.hovered.weak_bg_fill;
    let at = |harness: &Harness<'static, Fixture>| crate::test_support::filled_circles(harness, hover_fill);

    harness.hover_at(days[3].1.center());
    harness.run();
    let on_another_day = at(&harness);
    harness.hover_at(days[20].1.center());
    harness.run();
    let on_the_selected = at(&harness);

    assert_eq!(on_another_day, [(days[3].1.center(), MARK_DIAMETER)]);
    assert_eq!(on_the_selected, []);
    let filled = crate::test_support::filled_circles(&harness, visuals.selection.bg_fill);
    assert_eq!(filled, [(days[20].1.center(), MARK_DIAMETER)]);
}
