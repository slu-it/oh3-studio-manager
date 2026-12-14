//! The toolbar's Day | Week | Month control shows its labels whole.

use super::*;

/// Whether the text painted as exactly `text` in the last frame was cut short (elided) rather than laid out whole;
/// every text painted so, or none.
fn elided(harness: &Harness<'static, Fixture>, text: &str) -> Vec<bool> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.elided),
            _ => None,
        })
        .collect()
}

#[rstest::rstest]
#[case::german("de", ["Tag", "Woche", "Monat"])]
#[case::english("en", ["Day", "Week", "Month"])]
fn no_label_of_the_mode_control_is_cut_short(#[case] locale: &str, #[case] labels: [&str; 3]) {
    let harness = Fixture::new().harness(locale);

    for label in labels {
        assert_eq!(elided(&harness, label), [false], "{label} is cut");
    }
}
