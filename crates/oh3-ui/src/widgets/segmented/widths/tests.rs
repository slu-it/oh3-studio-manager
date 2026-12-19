//! The widths of the segments, and the control laid out with them.

use egui::accesskit::Role;
use egui::{TextStyle, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;

use super::super::{TEXT_PADDING, show};
use super::*;

#[rstest]
#[case::equal_when_they_fit(1000.0, &[50.0, 80.0, 60.0], &[120.0, 120.0, 120.0], 10.0)]
#[case::label_widths_when_equal_ones_cut(500.0, &[200.0, 40.0, 60.0], &[220.0, 60.0, 80.0], 10.0)]
#[case::padding_is_twice_ten_not_twelve(645.0, &[200.0, 40.0, 60.0], &[220.0, 60.0, 80.0], 10.0)]
#[case::equal_just_fitting(660.0, &[200.0, 40.0, 60.0], &[220.0, 220.0, 220.0], 10.0)]
#[case::less_padding_when_only_that_fits(330.0, &[200.0, 40.0, 60.0], &[210.0, 50.0, 70.0], 5.0)]
#[case::less_padding_just_below_the_full_one(340.0, &[200.0, 40.0, 60.0], &[213.33, 53.33, 73.33], 6.66)]
#[case::no_padding_when_the_bare_labels_just_fit(300.0, &[200.0, 40.0, 60.0], &[200.0, 40.0, 60.0], 0.0)]
#[case::scaled_when_even_the_bare_labels_do_not_fit(180.0, &[200.0, 40.0, 60.0], &[120.0, 24.0, 36.0], 0.0)]
fn the_segments_are_equal_when_they_fit_and_follow_their_labels_with_less_padding_as_the_room_shrinks(
    #[case] available: f32,
    #[case] labels: &[f32],
    #[case] expected: &[f32],
    #[case] padding: f32,
) {
    let got = segment_widths(available, labels);

    assert_eq!(got.segments.len(), expected.len());
    for (width, want) in got.segments.iter().zip(expected) {
        assert!((width - want).abs() < 0.05, "{got:?} is not {expected:?}");
    }
    assert!(
        (got.padding - padding).abs() < 0.05,
        "{got:?}: padding is not {padding}"
    );
    assert!(
        got.segments.iter().sum::<f32>() <= available + 0.01,
        "{got:?} wider than {available}"
    );
    let bare: f32 = labels.iter().sum();
    if bare <= available {
        for (width, label) in got.segments.iter().zip(labels) {
            assert!(
                width - 2.0 * got.padding >= label - 0.001,
                "{got:?} cuts a label of {label}"
            );
        }
    }
}

/// A `show` control with a long label among short ones in a window `width` wide, and the labels' galley widths.
/// A control's state: the selected value and the room the control was given.
type Control = Harness<'static, (u8, f32)>;

fn mixed_control(width: f32) -> (Control, Vec<(String, f32)>) {
    let labels = ["Eintragsarten", "Planung", "Aus"];
    let mut harness = Harness::builder()
        .with_size(vec2(width, 200.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            move |ui, (value, room): &mut (u8, f32)| {
                *room = ui.available_width();
                let options: Vec<(u8, String)> = labels
                    .iter()
                    .zip(0..)
                    .map(|(label, n)| (n, (*label).to_owned()))
                    .collect();
                show(ui, "mixed", &options, value);
            },
            (0, 0.0),
        );
    harness.run();
    let font = harness.ctx.global_style().text_styles[&TextStyle::Button].clone();
    let widths = labels
        .iter()
        .map(|label| {
            let galley = harness
                .ctx
                .fonts_mut(|fonts| fonts.layout_no_wrap((*label).to_owned(), font.clone(), egui::Color32::WHITE));
            ((*label).to_owned(), galley.size().x)
        })
        .collect();
    (harness, widths)
}

#[test]
fn where_equal_segments_would_cut_a_label_each_is_as_wide_as_its_label_with_the_padding() {
    let (harness, labels) = mixed_control(330.0);

    let segment = |label: &str| harness.get_by_role_and_label(Role::Button, label).rect();
    let widest = labels.iter().map(|(_, width)| *width).fold(0.0, f32::max);
    let room = harness.state().1;
    assert!(
        3.0 * (widest + 2.0 * TEXT_PADDING) > room,
        "setup: equal segments would cut {widest} in {room}"
    );
    for (label, galley) in &labels {
        let width = segment(label).width();
        assert!(
            (width - (galley + 2.0 * TEXT_PADDING)).abs() < 0.5,
            "{label}: {width} for a label of {galley}"
        );
    }
    let left = segment("Eintragsarten").left();
    let right = segment("Aus").right();
    assert!(right - left <= room + 0.01, "the control is wider than its {room}");
    assert!(
        segment("Eintragsarten").width() > segment("Aus").width(),
        "equal after all"
    );
}

#[test]
fn where_equal_segments_fit_they_stay_equal() {
    let (harness, _labels) = mixed_control(800.0);

    let width = |label: &str| harness.get_by_role_and_label(Role::Button, label).rect().width();
    assert!((width("Eintragsarten") - width("Aus")).abs() < 0.5);
    assert!((width("Planung") - width("Aus")).abs() < 0.5);
}
