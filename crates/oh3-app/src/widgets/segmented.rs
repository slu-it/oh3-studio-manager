//! A segmented control (iPad style): a row of equal segments in a rounded container, the selected one filled.

use egui::accesskit::Role;
use egui::{Id, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2};

use crate::style::MIN_TOUCH;

/// Narrowest a segment gets, so short labels do not make a cramped control.
const MIN_SEGMENT_WIDTH: f32 = 120.0;
/// Corner radius of the container; the selected segment's is `INSET` smaller.
const CORNER: f32 = 10.0;
/// Gap between the container's edge and a segment's fill.
const INSET: f32 = 3.0;
/// Space kept free left and right of a segment's text.
const TEXT_PADDING: f32 = 10.0;

/// Draws one segment per `(value, label)` in `options` and sets `selected` to the value of a clicked segment (or of a
/// focused one the user activates with Enter or Space). Returns whether the selection changed. `id_salt` tells
/// several controls on one page apart. Each segment is at least `MIN_TOUCH` tall; the control is as wide as
/// `available_width` allows, but at most as wide as its segments need.
pub(crate) fn show<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &'static str,
    options: &[(T, String)],
    selected: &mut T,
) -> bool {
    let id = ui.scope_id().with(id_salt);
    let count = as_f32(options.len().max(1));
    let width = ui
        .available_width()
        .min(count * MIN_SEGMENT_WIDTH.max(widest_label(ui, options) + 2.0 * TEXT_PADDING));
    let (container, _) = ui.allocate_exact_size(vec2(width, MIN_TOUCH), Sense::hover());
    if ui.is_rect_visible(container) {
        ui.painter()
            .rect_filled(container, CORNER, ui.visuals().extreme_bg_color);
    }
    let segment_width = container.width() / count;
    let mut chosen = None;
    for (index, (value, label)) in options.iter().enumerate() {
        let left = container.left() + segment_width * as_f32(index);
        let rect = egui::Rect::from_min_max(
            pos2(left, container.top()),
            pos2(left + segment_width, container.bottom()),
        );
        let is_selected = value == selected;
        let response = ui.interact(rect, segment_id(id, index), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_selected, label));
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact_selectable(&response, is_selected);
            if is_selected || response.hovered() || response.has_focus() {
                ui.painter()
                    .rect_filled(rect.shrink(INSET), CORNER - INSET, visuals.weak_bg_fill);
            }
            let galley = WidgetText::from(label.as_str()).into_galley(
                ui,
                Some(TextWrapMode::Truncate),
                (segment_width - 2.0 * TEXT_PADDING).max(0.0),
                TextStyle::Button,
            );
            let top = rect.center().y - galley.size().y / 2.0;
            let left = rect.center().x - galley.size().x / 2.0;
            ui.painter().galley(pos2(left, top), galley, visuals.text_color());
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

/// A segment count or index as a coordinate factor; a control never has anywhere near 65 535 segments.
fn as_f32(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

fn segment_id(control: Id, index: usize) -> Id {
    control.with(("segment", index))
}

fn widest_label<T>(ui: &Ui, options: &[(T, String)]) -> f32 {
    options
        .iter()
        .map(|(_, label)| {
            WidgetText::from(label.as_str())
                .into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Button)
                .size()
                .x
        })
        .fold(0.0, f32::max)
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
