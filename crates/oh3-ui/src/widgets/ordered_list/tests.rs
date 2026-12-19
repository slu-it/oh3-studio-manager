//! Tests of what only the generic list adds to the Studios page's: rows with a pattern swatch, with an accessible
//! suffix, and whose label is no button. The rest is tested through the Studios page.

use super::*;
use crate::test_support::shapes;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::TypePattern;

/// What the test list shows and what the user did with it.
#[derive(Default)]
struct State {
    leading: Leading,
    accessible_suffix: Option<&'static str>,
    trailing_icon: Option<&'static str>,
    opens: bool,
    /// Replaces the label.
    long_label: Option<String>,
    outcome: Outcome<u8>,
}

// The test rows' default: a plain pattern swatch, which paints only its grey rectangle.
impl Default for Leading {
    fn default() -> Self {
        Self::Pattern(TypePattern::Plain)
    }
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
                    leading: state.leading,
                    accessible_suffix: state.accessible_suffix,
                    trailing_icon: state.trailing_icon,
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
fn a_clickable_row_with_an_accessible_suffix_is_a_button_named_with_it() {
    let harness = list(State {
        accessible_suffix: Some("Punkte"),
        opens: true,
        ..State::default()
    });

    harness.get_by_role_and_label(Role::Button, "Ärger, Punkte");
}

#[test]
fn a_row_with_a_dot_paints_it_before_its_label() {
    let harness = list(State {
        leading: Leading::Dot(Color32::from_rgb(1, 2, 3)),
        opens: true,
        ..State::default()
    });

    let row = harness.get_by_role_and_label(Role::Button, "Ärger").rect();
    assert_eq!(circles(&harness), 1);
    assert!(text(&harness, "Ärger").2.left() > row.left() + TEXT_INDENT + DOT);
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

// Measured in the real app: a hover-only label took egui's non-interactive text colour, so the entry type names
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

#[rstest::rstest]
#[case::plain(TypePattern::Plain)]
#[case::dots(TypePattern::Dots)]
fn a_pattern_row_paints_a_28_by_18_swatch_in_the_slot_and_aligns_label_and_add_row_after_it(
    #[case] pattern: TypePattern,
) {
    let harness = list(State {
        leading: Leading::Pattern(pattern),
        opens: true,
        ..State::default()
    });

    let row = harness.get_by_role_and_label(Role::Button, "Ärger").rect();
    let swatches = crate::test_support::filled(&harness, crate::type_patterns::grey(true));
    let size = vec2(28.0, 18.0);
    let expected = Rect::from_center_size(pos2(row.left() + TEXT_INDENT + 14.0, row.center().y), size);
    assert_eq!(swatches, [(expected, egui::CornerRadius::same(3))]);
    let (label, add) = (text(&harness, "Ärger").2.left(), text(&harness, "Add").2.left());
    assert_eq!(label, expected.right() + 8.0);
    assert_eq!(add, label);
}

/// How many pattern dots (filled circles in the pattern colour) the list painted.
fn dots(harness: &Harness<'static, State>) -> usize {
    let grey = crate::type_patterns::grey(true);
    let color = crate::type_patterns::color(grey, crate::studio_colors::contrast_mark(grey));
    crate::test_support::filled_circles(harness, color).len()
}

#[test]
fn a_dotted_swatch_has_its_dots_and_a_plain_one_has_none() {
    let plain = list(State {
        leading: Leading::Pattern(TypePattern::Plain),
        ..State::default()
    });
    let dotted = list(State {
        leading: Leading::Pattern(TypePattern::Dots),
        ..State::default()
    });

    assert_eq!(dots(&plain), 0);
    assert_ne!(dots(&dotted), 0);
}

#[test]
fn an_accessible_suffix_is_part_of_the_rows_name_and_is_not_painted() {
    let harness = list(State {
        accessible_suffix: Some("Punkte"),
        ..State::default()
    });

    harness.get_by_label("Ärger, Punkte");
    let painted = shapes(&harness)
        .into_iter()
        .any(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == "Punkte"));
    assert!(!painted, "suffix painted");
}

#[test]
fn a_trailing_icon_is_painted_after_the_label_in_its_colour_before_the_pencil_and_is_no_node() {
    let harness = list(State {
        trailing_icon: Some(egui_phosphor::regular::USER),
        ..State::default()
    });

    let (_, label_color, label) = text(&harness, "Ärger");
    let (_, icon_color, icon) = text(&harness, egui_phosphor::regular::USER);
    let pencil = harness.get_by_label("edit").rect();
    assert!(
        icon.left() > label.right(),
        "icon {icon:?} not after the label {label:?}"
    );
    assert!(
        icon.right() < pencil.left(),
        "icon {icon:?} not before the pencil {pencil:?}"
    );
    assert_eq!(icon_color, label_color);
    assert!(
        harness.query_by_label(egui_phosphor::regular::USER).is_none(),
        "icon has a node"
    );
}

// The label is cut to the room the icon leaves: the icon ends inside the name area (where the text indent ends too) and
// within a character of its end. Different characters cut the label at different places.
#[rstest::rstest]
#[case::wide("W")]
#[case::narrow("i")]
#[case::mixed("Wim.")]
#[case::dots(".")]
fn a_long_label_is_cut_to_leave_room_for_the_trailing_icon_and_not_more(#[case] unit: &str) {
    let harness = list(State {
        trailing_icon: Some(egui_phosphor::regular::USER),
        long_label: Some(unit.repeat(200)),
        ..State::default()
    });

    let icon = text(&harness, egui_phosphor::regular::USER).2;
    let pencil = harness.get_by_label("edit").rect();
    let end = pencil.left() - TEXT_INDENT;
    assert!(icon.right() <= end + 0.01, "icon {icon:?} runs past {end}");
    assert!(
        end - icon.right() < 20.0,
        "icon {icon:?} leaves {} free",
        end - icon.right()
    );
}
