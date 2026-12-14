//! The toolbar's Day | Week | Month control shows its labels whole.

use super::*;

#[rstest::rstest]
#[case::german("de", ["Tag", "Woche", "Monat"])]
#[case::english("en", ["Day", "Week", "Month"])]
fn no_label_of_the_mode_control_is_cut_short(#[case] locale: &str, #[case] labels: [&str; 3]) {
    let harness = Fixture::new().harness(locale);

    for label in labels {
        assert_eq!(elided(&harness, label), [false], "{label} is cut");
    }
}
