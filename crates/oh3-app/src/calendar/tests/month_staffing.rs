//! The staffing stripes on the month view's chips (ADR 0018): which chips have one, its colour, and the end of the name.

use super::month::month;
use super::staffing::{TUESDAY, amber, event, marked, overlapping, red, staffed, tuesday};
use super::*;
use crate::test_support::shapes;

/// The staffed fixture in the month view, six weeks in the body: two chips fit in a day's cell.
fn in_month(entries: Vec<CalendarEntry>) -> Fixture {
    let mut fixture = staffed(entries);
    fixture.state = month().state;
    fixture
}

/// [`in_month`] with few weeks and tall cells: all the chips of a day are shown (the lower weeks need a scroll).
fn tall(entries: Vec<CalendarEntry>) -> Fixture {
    let mut fixture = staffed(entries);
    fixture.state = month().weeks(2).state;
    fixture
}

/// The points of every convex polygon painted filled with `color`.
fn paths(harness: &Harness<'static, Fixture>, color: Color32) -> Vec<Vec<Pos2>> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Path(path) if path.fill == color => Some(path.points),
            _ => None,
        })
        .collect()
}

/// The stripes of `color` that lie in `chip`: their bounds.
fn stripes(harness: &Harness<'static, Fixture>, color: Color32, chip: Rect) -> Vec<Rect> {
    paths(harness, color)
        .iter()
        .map(|points| Rect::from_points(points))
        .filter(|bounds| chip.contains_rect(*bounds))
        .collect()
}

#[test]
fn a_chip_with_an_overlap_has_a_red_stripe_on_its_left_edge_and_one_with_only_a_short_break_an_amber_one() {
    // Shooting overlaps Portrait and starts in Pause's break; Pause only ends too close to Shooting.
    let entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "Shooting"),
        event(2, 2, TODAY, "11:00", "13:00", "Portrait"),
        event(3, 2, TODAY, "09:00", "10:00", "Pause"),
    ];
    let harness = tall(entries).harness("de");
    let chip = |name: &str| rect_of(&harness, Role::Button, name);
    let shooting = chip("Shooting, 10:00–12:00, A, Event, Personalkonflikt");
    let pause = chip("Pause, 09:00–10:00, B, Event, Personalkonflikt");

    let red_on_shooting = stripes(&harness, red(&harness), shooting);
    assert_eq!(red_on_shooting.len(), 1, "{red_on_shooting:?}");
    let stripe = red_on_shooting[0];
    assert_eq!(stripe.left(), shooting.left());
    assert!((stripe.width() - 3.0).abs() < 0.01, "{stripe:?}");
    assert!(
        stripe.top() - shooting.top() < 0.5 && shooting.bottom() - stripe.bottom() < 0.5,
        "{stripe:?} does not run along {shooting:?}"
    );
    assert_eq!(
        stripes(&harness, amber(&harness), shooting),
        [],
        "red, not amber, on Shooting"
    );
    assert_eq!(stripes(&harness, amber(&harness), pause).len(), 1);
    assert_eq!(stripes(&harness, red(&harness), pause), []);
}

#[test]
fn the_stripe_is_cut_to_the_chips_rounded_corner() {
    let harness = in_month(overlapping(TODAY)).harness("de");
    let chip = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Personalkonflikt",
    );

    let polygons = paths(&harness, red(&harness));

    assert!(
        polygons.iter().all(|points| !points.contains(&chip.min)),
        "{polygons:?}"
    );
    assert!(polygons.iter().any(|points| points.len() > 4), "{polygons:?}");
}

#[test]
fn yesterdays_chips_have_no_stripe_and_todays_have() {
    let mut entries = overlapping(TODAY);
    entries.extend([
        event(3, 1, TUESDAY, "10:00", "12:00", "Heute A"),
        event(4, 2, TUESDAY, "11:00", "13:00", "Heute B"),
    ]);
    let mut fixture = in_month(entries);
    fixture.now = tuesday();

    let harness = fixture.harness("de");

    let chip = |name: &str| rect_of(&harness, Role::Button, name);
    for name in ["Shooting, 10:00–12:00, A, Event", "Portrait, 11:00–13:00, B, Event"] {
        assert_eq!(stripes(&harness, red(&harness), chip(name)), [], "{name}");
    }
    for name in [
        "Heute A, 10:00–12:00, A, Event, Personalkonflikt",
        "Heute B, 11:00–13:00, B, Event, Personalkonflikt",
    ] {
        assert_eq!(stripes(&harness, red(&harness), chip(name)).len(), 1, "{name}");
    }
}

#[test]
fn until_the_number_of_people_working_is_known_no_chip_has_a_stripe() {
    let mut fixture = in_month(overlapping(TODAY));
    fixture.people = None;

    let harness = fixture.harness("de");

    assert_eq!(paths(&harness, red(&harness)), Vec::<Vec<Pos2>>::new());
    assert!(!marked(&harness, "Shooting, 10:00–12:00, A, Event"));
}

#[test]
fn a_marked_chip_says_staffing_conflict_at_the_end_of_its_name() {
    let mut entries = overlapping(TODAY);
    entries.push(event(3, 2, TODAY, "15:00", "16:00", "Allein"));

    let harness = tall(entries).harness("en");

    harness.get_by_label("Shooting, 10:00–12:00, A, Event, staffing conflict");
    harness.get_by_label("Allein, 15:00–16:00, B, Event");
}

#[test]
fn a_chip_has_no_hover_text_for_its_conflict() {
    let mut harness = in_month(overlapping(TODAY)).harness("de");
    let chip = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Personalkonflikt",
    );

    harness.hover_at(chip.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let tooltips = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().starts_with("Überschneidung")))
        .count();
    assert_eq!(tooltips, 0);
}
