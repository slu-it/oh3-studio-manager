//! A segmented control (iPad style): a row of segments in a rounded container, the selected one filled. The segments
//! are equally wide where that cuts no label, else as wide as their labels (`widths.rs`).

use egui::accesskit::Role;
use egui::{Id, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2};

use crate::style::{CARD_CORNER, MIN_TOUCH, keep_focus_in_view};

mod widths;
use widths::{label_widths, segment_widths};

/// Narrowest a segment gets, so short labels do not make a cramped control.
const MIN_SEGMENT_WIDTH: f32 = 120.0;
/// Gap between the container's edge and a segment's fill.
const INSET: f32 = 3.0;
/// Corner radius of a segment's fill: concentric with the container's.
const FILL_CORNER: f32 = CARD_CORNER - INSET;
/// Space kept free left and right of a segment's text.
const TEXT_PADDING: f32 = 10.0;

/// Draws one segment per `(value, label)` in `options` and sets `selected` to the value of a clicked segment (or of a
/// focused one the user activates with Enter or Space). Returns whether the selection changed. `id_salt` tells
/// several controls on one page apart. Each segment is at least `MIN_TOUCH` tall; the control is as wide as
/// `available_width` allows, but at most as wide as its segments need: segments are equally wide, unless that would cut a
/// label, and then each is as wide as its label with the padding.
pub fn show<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &'static str,
    options: &[(T, String)],
    selected: &mut T,
) -> bool {
    let widths = segment_widths(ui.available_width(), &label_widths(ui, options));
    show_with_widths(
        ui,
        id_salt,
        options,
        selected,
        &widths.segments,
        widths.padding,
        TextWrapMode::Truncate,
    )
}

/// [`show`], as wide as its labels need and not wider (no minimum segment width), whatever room `ui` has: each segment
/// keeps `padding` free left and right of the widest label, so no label is ever cut.
pub fn show_fitted<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &'static str,
    options: &[(T, String)],
    selected: &mut T,
    padding: f32,
) -> bool {
    let count = as_f32(options.len().max(1));
    let width = fitted_width(count, widest_label(ui, options), padding);
    let widths = vec![width / count; options.len()];
    show_with_widths(ui, id_salt, options, selected, &widths, padding, TextWrapMode::Extend)
}

/// [`show`] for segments `widths` wide, which keep `padding` free left and right of their text, laid out in `wrap`
/// (`Extend`: never elided, whatever rounding leaves of the room).
fn show_with_widths<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &'static str,
    options: &[(T, String)],
    selected: &mut T,
    widths: &[f32],
    padding: f32,
    wrap: TextWrapMode,
) -> bool {
    let id = ui.scope_id().with(id_salt);
    let (container, _) = ui.allocate_exact_size(vec2(widths.iter().sum(), MIN_TOUCH), Sense::hover());
    if ui.is_rect_visible(container) {
        ui.painter()
            .rect_filled(container, CARD_CORNER, ui.visuals().extreme_bg_color);
    }
    let mut chosen = None;
    for (index, (value, label)) in options.iter().enumerate() {
        let rect = segment_rect(container, widths, index);
        let is_selected = value == selected;
        let response = ui.interact(rect, segment_id(id, index), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_selected, label));
        keep_focus_in_view(&response);
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact_selectable(&response, is_selected);
            if is_filled(is_selected, response.hovered(), response.has_focus()) {
                ui.painter()
                    .rect_filled(rect.shrink(INSET), FILL_CORNER, visuals.weak_bg_fill);
            }
            let galley = WidgetText::from(label.as_str()).into_galley(
                ui,
                Some(wrap),
                text_width(rect.width(), padding),
                TextStyle::Button,
            );
            ui.painter()
                .galley(centered_origin(rect, galley.size()), galley, visuals.text_color());
        }
        if response.clicked() {
            chosen = Some(*value);
        }
    }
    match chosen {
        Some(value) if value != *selected => {
            *selected = value;
            true
        }
        _ => false,
    }
}

/// Width of a control with `count` segments for a widest label of `widest`: each segment fits the label with padding and
/// is at least `MIN_SEGMENT_WIDTH`, but the whole never exceeds `available`.
fn control_width(available: f32, count: f32, widest: f32) -> f32 {
    available.min(count * MIN_SEGMENT_WIDTH.max(widest + 2.0 * TEXT_PADDING))
}

/// Width of a control with `count` segments for a widest label of `widest`: each segment just fits the label with its
/// `padding` on both sides.
fn fitted_width(count: f32, widest: f32, padding: f32) -> f32 {
    count * (widest + 2.0 * padding)
}

/// The `index`th segment of `container`, the segments `widths` wide one after the other.
fn segment_rect(container: egui::Rect, widths: &[f32], index: usize) -> egui::Rect {
    let left = container.left() + widths[..index].iter().sum::<f32>();
    let width = widths.get(index).copied().unwrap_or_default();
    egui::Rect::from_min_max(pos2(left, container.top()), pos2(left + width, container.bottom()))
}

/// Widest a label may be inside a segment of `segment_width` that keeps `padding` free on each side.
fn text_width(segment_width: f32, padding: f32) -> f32 {
    (segment_width - 2.0 * padding).max(0.0)
}

/// Top left corner that centres something of `size` in `rect`.
fn centered_origin(rect: egui::Rect, size: egui::Vec2) -> egui::Pos2 {
    pos2(rect.center().x - size.x / 2.0, rect.center().y - size.y / 2.0)
}

/// Whether a segment gets a fill: the selected one, and the one under the pointer or focused.
fn is_filled(selected: bool, hovered: bool, focused: bool) -> bool {
    selected || hovered || focused
}

/// A segment count or index as a coordinate factor; a control never has anywhere near 65 535 segments.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

fn segment_id(control: Id, index: usize) -> Id {
    control.with(("segment", index))
}

fn widest_label<T>(ui: &Ui, options: &[(T, String)]) -> f32 {
    label_widths(ui, options).into_iter().fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable};
    use rstest::rstest;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Pick {
        A,
        B,
        C,
    }

    fn options() -> Vec<(Pick, String)> {
        vec![
            (Pick::A, "Alpha".into()),
            (Pick::B, "Beta".into()),
            (Pick::C, "Gamma".into()),
        ]
    }

    /// A control on `Pick::A`; the state holds the selection and how often it reported a change.
    fn harness() -> Harness<'static, (Pick, usize)> {
        let mut harness = Harness::builder()
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, state: &mut (Pick, usize)| {
                    if show(ui, "pick", &options(), &mut state.0) {
                        state.1 += 1;
                    }
                },
                (Pick::A, 0),
            );
        harness.run();
        harness
    }

    /// The rects painted in the last frame with their corner radius, nested shape lists flattened.
    fn painted_rects(harness: &Harness<'static, (Pick, usize)>) -> Vec<(egui::Rect, egui::CornerRadius)> {
        fn collect(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::CornerRadius)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, out)),
                egui::Shape::Rect(rect) => out.push((rect.rect, rect.corner_radius)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &harness.output().shapes {
            collect(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn the_selected_segment_is_filled_inset_in_the_container_with_concentric_corners() {
        let harness = harness();
        let segment = harness.get_by_role_and_label(Role::Button, "Alpha").rect();

        let rects = painted_rects(&harness);

        // The container's corners are 10 pt; the fill sits 3 pt inside, so its corners are 10 - 3 = 7 pt.
        let fills: Vec<_> = rects
            .iter()
            .filter(|(_, radius)| *radius == egui::CornerRadius::same(7))
            .collect();
        assert_eq!(fills.len(), 1, "{rects:?}");
        assert_eq!(fills[0].0, segment.shrink(3.0));
        assert!(
            rects
                .iter()
                .any(|(rect, radius)| *radius == egui::CornerRadius::same(10)
                    && rect.height() == MIN_TOUCH
                    && rect.contains_rect(segment)),
            "no container: {rects:?}"
        );
    }

    #[test]
    fn clicking_a_segment_selects_it_and_reports_the_change() {
        let mut harness = harness();

        harness.get_by_role_and_label(Role::Button, "Beta").click();
        harness.run();

        assert_eq!(*harness.state(), (Pick::B, 1));
    }

    #[test]
    fn clicking_the_selected_segment_changes_nothing() {
        let mut harness = harness();

        harness.get_by_role_and_label(Role::Button, "Alpha").click();
        harness.run();

        assert_eq!(*harness.state(), (Pick::A, 0));
    }

    #[test]
    fn only_the_selected_segment_reports_selected() {
        let mut harness = harness();
        harness.get_by_role_and_label(Role::Button, "Gamma").click();
        harness.run();

        let toggled = |label: &str| {
            harness
                .get_by_role_and_label(Role::Button, label)
                .accesskit_node()
                .toggled()
        };
        assert_eq!(
            [toggled("Alpha"), toggled("Beta"), toggled("Gamma")],
            [
                Some(egui::accesskit::Toggled::False),
                Some(egui::accesskit::Toggled::False),
                Some(egui::accesskit::Toggled::True)
            ]
        );
    }

    #[test]
    fn every_segment_is_at_least_a_touch_target_tall_and_the_segments_are_equally_wide() {
        let harness = harness();

        let rects: Vec<egui::Rect> = ["Alpha", "Beta", "Gamma"]
            .map(|label| harness.get_by_role_and_label(Role::Button, label).rect())
            .into();

        for rect in &rects {
            assert!(rect.height() >= MIN_TOUCH, "{rect:?}");
            assert!((rect.width() - rects[0].width()).abs() < 0.5, "{rects:?}");
        }
        assert!(rects[0].right() <= rects[1].left() + 0.5 && rects[1].right() <= rects[2].left() + 0.5);
    }

    #[rstest]
    #[case::fits_the_minimum(1000.0, 3.0, 50.0, 360.0)]
    #[case::wide_label_widens(1000.0, 3.0, 200.0, 660.0)]
    #[case::cut_to_the_room(300.0, 3.0, 50.0, 300.0)]
    fn the_width_fits_the_labels_within_the_room(
        #[case] available: f32,
        #[case] count: f32,
        #[case] widest: f32,
        #[case] expected: f32,
    ) {
        assert!((control_width(available, count, widest) - expected).abs() < 0.01);
    }

    #[test]
    fn a_fitted_control_is_as_wide_as_its_widest_label_and_the_padding_need_in_every_segment() {
        assert_eq!(fitted_width(3.0, 50.0, 6.0), 186.0);
    }

    /// The texts painted in the last frame with whether each was elided (cut short with "…").
    fn painted_elided(harness: &Harness<'static, u8>) -> Vec<(String, bool)> {
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => Some((shape.galley.text().to_owned(), shape.galley.elided)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_fitted_control_is_not_widened_to_the_minimum_and_has_equal_segments() {
        let mut harness = Harness::builder()
            .with_size(vec2(100.0, 200.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, value: &mut u8| {
                    let options = [(0, "Tag".to_owned()), (1, "Woche".to_owned())];
                    show_fitted(ui, "fit", &options, value, 6.0);
                },
                0,
            );
        harness.run();

        let tag = harness.get_by_role_and_label(Role::Button, "Tag").rect();
        let week = harness.get_by_role_and_label(Role::Button, "Woche").rect();

        // Equal segments, each the widest label ("Woche", about 50 pt) and 6 pt on both sides.
        assert!((tag.width() - week.width()).abs() < 0.5, "{tag:?} {week:?}");
        assert!(tag.width() < MIN_SEGMENT_WIDTH, "{tag:?}");
        assert!(week.width() > 55.0, "{week:?}");
    }

    /// A control of `width` for the labels "Tag" and "Woche" with segments' text laid out in `wrap`.
    fn narrow_control(width: f32, wrap: TextWrapMode) -> Harness<'static, u8> {
        let mut harness = Harness::builder()
            .with_size(vec2(400.0, 200.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                move |ui, value: &mut u8| {
                    let options = [(0, "Tag".to_owned()), (1, "Woche".to_owned())];
                    show_with_widths(ui, "narrow", &options, value, &[width / 2.0; 2], 0.0, wrap);
                },
                0,
            );
        harness.run();
        harness
    }

    #[rstest]
    #[case::truncated(TextWrapMode::Truncate, true)]
    #[case::extended(TextWrapMode::Extend, false)]
    fn a_segment_too_narrow_for_its_label_cuts_it_only_when_truncating(#[case] wrap: TextWrapMode, #[case] cut: bool) {
        let harness = narrow_control(60.0, wrap);

        let woche = painted_elided(&harness).into_iter().find(|(text, _)| text == "Woche");

        assert_eq!(woche, Some(("Woche".to_owned(), cut)));
    }

    #[rstest]
    #[case::one(1.0)]
    #[case::retina(2.0)]
    #[case::odd(1.5)]
    fn a_fitted_control_cuts_no_label_at_any_pixel_density(#[case] pixels_per_point: f32) {
        let mut harness = Harness::builder()
            .with_size(vec2(1200.0, 200.0))
            .with_pixels_per_point(pixels_per_point)
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, value: &mut u8| {
                    let options = [
                        (0, "Tag".to_owned()),
                        (1, "Woche".to_owned()),
                        (2, "Monat".to_owned()),
                        (3, "Week".to_owned()),
                        (4, "Month".to_owned()),
                        (5, "Verkleinern".to_owned()),
                    ];
                    show_fitted(ui, "fit", &options, value, 0.0);
                },
                0,
            );
        harness.run();

        let painted = painted_elided(&harness);

        for label in ["Tag", "Woche", "Monat", "Week", "Month", "Verkleinern"] {
            assert!(
                painted.contains(&(label.to_owned(), false)),
                "{label} is cut: {painted:?}"
            );
        }
    }

    #[test]
    fn segments_follow_each_other_by_their_widths() {
        let container = egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 44.0));

        let rects: Vec<_> = (0..3)
            .map(|index| segment_rect(container, &[60.0, 100.0, 140.0], index))
            .collect();

        assert_eq!(
            rects,
            [
                egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(60.0, 44.0)),
                egui::Rect::from_min_size(pos2(70.0, 20.0), vec2(100.0, 44.0)),
                egui::Rect::from_min_size(pos2(170.0, 20.0), vec2(140.0, 44.0)),
            ]
        );
    }

    #[rstest]
    #[case(100.0, 10.0, 80.0)]
    #[case(10.0, 10.0, 0.0)]
    #[case::tighter_padding(100.0, 6.0, 88.0)]
    fn the_text_keeps_its_padding_but_never_goes_negative(
        #[case] segment: f32,
        #[case] padding: f32,
        #[case] expected: f32,
    ) {
        assert!((text_width(segment, padding) - expected).abs() < 0.01);
    }

    #[test]
    fn the_origin_centres_the_size_in_the_rect() {
        let rect = egui::Rect::from_min_size(pos2(100.0, 200.0), vec2(120.0, 44.0));

        assert_eq!(centered_origin(rect, vec2(40.0, 20.0)), pos2(140.0, 212.0));
    }

    #[rstest]
    #[case(false, false, false, false)]
    #[case(true, false, false, true)]
    #[case(false, true, false, true)]
    #[case(false, false, true, true)]
    fn a_segment_is_filled_when_selected_hovered_or_focused(
        #[case] selected: bool,
        #[case] hovered: bool,
        #[case] focused: bool,
        #[case] filled: bool,
    ) {
        assert_eq!(is_filled(selected, hovered, focused), filled);
    }

    #[test]
    fn a_long_label_makes_its_segment_wider_than_the_minimum() {
        let mut harness = Harness::builder()
            .with_size(vec2(1500.0, 200.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, value: &mut u8| {
                    let options = [
                        (0, "Short".to_owned()),
                        (1, "A very long segment label indeed, wider".to_owned()),
                    ];
                    show(ui, "wide", &options, value);
                },
                0,
            );
        harness.run();

        let width = harness.get_by_role_and_label(Role::Button, "Short").rect().width();

        assert!(width > 2.0 * MIN_SEGMENT_WIDTH, "{width}");
    }

    #[rstest]
    #[case::enter(egui::Key::Enter)]
    #[case::space(egui::Key::Space)]
    fn a_focused_segment_is_selected_by_the_key(#[case] key: egui::Key) {
        let mut harness = harness();

        harness.get_by_role_and_label(Role::Button, "Gamma").focus();
        harness.run();
        harness.key_press(key);
        harness.run();

        assert_eq!(harness.state().0, Pick::C);
    }
}
