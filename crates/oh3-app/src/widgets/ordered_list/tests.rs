//! Tests of what only the generic list adds to the Studios page's: rows without a dot, with a trailing small text, and
//! whose label is no button. The rest is tested through the Studios page.

use super::*;
use crate::test_support::shapes;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// What the test list shows and what the user did with it.
#[derive(Default)]
struct State {
    dot: Option<Color32>,
    secondary: Option<&'static str>,
    opens: bool,
    /// Replaces the label.
    long_label: Option<String>,
    outcome: Outcome<u8>,
}

fn list(state: State) -> Harness<'static, State> {
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 300.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, state: &mut State| {
                let row = Row {
                    id: 1_u8,
                    label: state.long_label.as_deref().unwrap_or("Ärger"),
                    dot: state.dot,
                    secondary: state.secondary,
                    opens: state.opens,
                    edit_label: "edit".to_owned(),
                    delete_label: "delete".to_owned(),
                    move_label: "move".to_owned(),
                };
                let outcome = show(ui, &[row], "Add", "Empty", |_| {});
                if outcome.action.is_some() {
                    state.outcome = outcome;
                }
            },
            state,
        );
    harness.run();
    harness
}

/// A text painted in the list: its string, colour and rectangle.
fn text(harness: &Harness<'static, State>, needle: &str) -> (String, Color32, Rect) {
    let found: Vec<_> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == needle => {
                let color = text.galley.job.sections[0].format.color;
                let color = if color == Color32::PLACEHOLDER {
                    text.fallback_color
                } else {
                    color
                };
                Some((
                    text.galley.text().to_owned(),
                    color,
                    text.galley.rect.translate(text.pos.to_vec2()),
                ))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "texts {needle}: {found:?}");
    found.into_iter().next().unwrap()
}

fn circles(harness: &Harness<'static, State>) -> usize {
    shapes(harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Circle(_)))
        .count()
}

#[test]
fn a_row_without_a_dot_paints_none_and_starts_its_label_where_the_add_rows_text_starts() {
    let harness = list(State {
        opens: true,
        ..State::default()
    });

    let label = text(&harness, "Ärger");
    let add = text(&harness, "Add");
    assert_eq!(circles(&harness), 0);
    assert_eq!(label.2.left(), add.2.left());
}

#[test]
fn a_secondary_text_is_part_of_the_rows_accessible_name() {
    let harness = list(State {
        secondary: Some("striped"),
        ..State::default()
    });

    harness.get_by_label("Ärger, striped");
}

#[test]
fn a_clickable_row_with_a_secondary_text_is_a_button_named_with_it() {
    let harness = list(State {
        secondary: Some("striped"),
        opens: true,
        ..State::default()
    });

    harness.get_by_role_and_label(Role::Button, "Ärger, striped");
}

#[test]
fn a_row_with_a_dot_paints_it_before_its_label() {
    let harness = list(State {
        dot: Some(Color32::from_rgb(1, 2, 3)),
        opens: true,
        ..State::default()
    });

    let row = harness.get_by_role_and_label(Role::Button, "Ärger").rect();
    assert_eq!(circles(&harness), 1);
    assert!(text(&harness, "Ärger").2.left() > row.left() + TEXT_INDENT + DOT);
}

#[test]
fn a_secondary_text_follows_the_label_small_and_weak() {
    let harness = list(State {
        secondary: Some("striped"),
        opens: true,
        ..State::default()
    });

    let label = text(&harness, "Ärger");
    let secondary = text(&harness, "striped");
    let visuals = harness.ctx.global_style().visuals.clone();
    assert_eq!(secondary.1, visuals.weak_text_color());
    assert!(
        secondary.2.left() > label.2.right(),
        "{:?} not after {:?}",
        secondary.2,
        label.2
    );
    assert!(
        secondary.2.height() < label.2.height(),
        "not smaller: {:?} vs {:?}",
        secondary.2,
        label.2
    );
    assert!(
        (secondary.2.center().y - label.2.center().y).abs() < 3.0,
        "{:?} vs {:?}",
        secondary.2,
        label.2
    );
}

#[test]
fn the_secondary_text_starts_8_points_after_the_label() {
    let harness = list(State {
        secondary: Some("striped"),
        opens: true,
        ..State::default()
    });

    let label = text(&harness, "Ärger");
    let secondary = text(&harness, "striped");
    assert!(
        (secondary.2.left() - (label.2.right() + SECONDARY_GAP)).abs() < 0.5,
        "{:?} after {:?}",
        secondary.2,
        label.2
    );
}

#[test]
fn a_long_label_is_truncated_to_leave_room_for_the_secondary_text_before_the_row_end() {
    let long = "W".repeat(60);
    let mut harness = list(State {
        secondary: Some("striped"),
        opens: true,
        long_label: Some(long.clone()),
        ..State::default()
    });
    harness.run();

    let row = harness
        .get_by_role_and_label(Role::Button, &format!("{long}, striped"))
        .rect();
    let label = shapes(&harness)
        .into_iter()
        .find_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().starts_with('W') => Some((
                text.galley.rows.iter().map(|row| row.text()).collect::<String>(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .unwrap();
    let secondary = text(&harness, "striped");
    let limit = row.right() - TEXT_INDENT;
    assert!(label.0.ends_with('…'), "{}", label.0);
    assert!(
        label.1.right() + SECONDARY_GAP <= secondary.2.left() + 0.5,
        "{:?} {:?}",
        label.1,
        secondary.2
    );
    assert!(secondary.2.right() <= limit + 0.5, "{:?} past {limit}", secondary.2);
    assert!(
        secondary.2.right() > limit - 20.0,
        "{:?} far short of {limit}",
        secondary.2
    );
}

#[test]
fn hovering_a_label_that_does_not_open_highlights_nothing() {
    let mut harness = list(State::default());
    let name = harness.get_by_label("Ärger").rect();
    harness.get_by_label("Ärger").hover();
    harness.run();

    let highlight = name.shrink2(HIGHLIGHT_INSET);
    let filled: Vec<_> = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.rect == highlight))
        .collect();
    assert!(filled.is_empty(), "{filled:?}");
}

#[test]
fn a_row_without_a_secondary_text_has_none() {
    let harness = list(State {
        opens: true,
        ..State::default()
    });

    let texts = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == "striped"))
        .count();
    assert_eq!(texts, 0);
}

#[test]
fn a_clicked_label_opens_when_the_row_opens() {
    let mut harness = list(State {
        opens: true,
        ..State::default()
    });

    harness.get_by_role_and_label(Role::Button, "Ärger").click();
    harness.run();

    assert_eq!(harness.state().outcome.action, Some((1, RowAction::Open)));
}

#[test]
fn a_label_of_a_row_that_does_not_open_is_no_button() {
    let mut harness = list(State::default());

    assert!(harness.query_by_role_and_label(Role::Button, "Ärger").is_none());
    harness.get_by_label("Ärger").click();
    harness.run();

    assert_eq!(harness.state().outcome.action, None);
}

// Measured in the real app: a hover-only label took egui's non-interactive text colour, so the booking type names
// looked weaker than the studio names.
#[test]
fn a_label_that_does_not_open_has_the_resting_colour_of_one_that_does() {
    let opening = text(
        &list(State {
            opens: true,
            ..State::default()
        }),
        "Ärger",
    )
    .1;

    let plain = text(&list(State::default()), "Ärger").1;

    assert_eq!(plain, opening);
}
