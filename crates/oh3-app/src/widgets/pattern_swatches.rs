//! The pattern picker of the entry type sheet: one grey swatch per pattern, in `TypePattern::ALL` order, wrapping when
//! the row is too narrow (ADR 0015, ADR 0009). Built like the studio sheet's colour swatches.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the type sheet and the list in the next commits (ADR 0015)"
    )
)]

use egui::accesskit::Role;
use egui::{Align2, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2};
use egui_phosphor::regular::CHECK;
use oh3_core::TypePattern;

use crate::studio_colors;
use crate::style::{BLOCK_CORNER, BODY, HIGHLIGHT_CORNER, ICON_HIGHLIGHT_GAP, MIN_TOUCH};
use crate::type_patterns;

/// Size of a swatch's filled rounded rectangle.
const SIZE: Vec2 = vec2(36.0, 24.0);
/// Width of the selected swatch's ring.
const RING_WIDTH: f32 = 2.0;
/// Space between the rectangle and the ring.
const RING_GAP: f32 = 2.0;

/// Draws the five swatches with `selected` marked; returns the pattern the user picked this frame, if any.
pub(crate) fn pattern_swatches(ui: &mut Ui, id: Id, selected: TypePattern) -> Option<TypePattern> {
    ui.horizontal_wrapped(|ui| {
        let mut picked = None;
        for pattern in TypePattern::ALL {
            if swatch(ui, id.with(pattern.key()), pattern, pattern == selected) {
                picked = Some(pattern);
            }
        }
        picked
    })
    .inner
}

/// One swatch in a `MIN_TOUCH` square hit area; reports itself as a radio button, `selected` or not, and returns
/// whether it was clicked (Space and Enter click it while it has the focus).
fn swatch(ui: &mut Ui, id: Id, pattern: TypePattern, selected: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(MIN_TOUCH), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    let name = type_patterns::name(pattern);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, &name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        // The rows' icon-button highlight; the ring goes on top of it.
        if response.hovered() || response.has_focus() {
            let highlight = ui.style().interact(&response).weak_bg_fill;
            painter.rect_filled(rect.shrink(ICON_HIGHLIGHT_GAP), HIGHLIGHT_CORNER, highlight);
        }
        let body = Rect::from_center_size(rect.center(), SIZE);
        type_patterns::swatch(painter, body, BLOCK_CORNER, pattern, ui.visuals().dark_mode);
        if selected {
            let stroke = Stroke::new(RING_WIDTH, ui.visuals().text_color());
            painter.rect_stroke(
                body.expand(RING_GAP),
                BLOCK_CORNER + RING_GAP,
                stroke,
                StrokeKind::Outside,
            );
            let mark = studio_colors::contrast_mark(type_patterns::grey(ui.visuals().dark_mode));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                CHECK,
                FontId::proportional(BODY),
                mark,
            );
        }
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{filled, filled_rects, shapes};
    use egui::accesskit::Toggled;
    use egui::{Color32, Pos2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable};

    /// The swatches with `selected` marked, and every pattern picked so far.
    struct Picker {
        selected: TypePattern,
        picked: Vec<TypePattern>,
    }

    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    fn picker(locale: &str, selected: TypePattern) -> Harness<'static, Picker> {
        picker_sized(locale, selected, 600.0)
    }

    fn picker_sized(locale: &str, selected: TypePattern, width: f32) -> Harness<'static, Picker> {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, picker: &mut Picker| {
                    picker
                        .picked
                        .extend(pattern_swatches(ui, Id::unique("picker"), picker.selected));
                },
                Picker {
                    selected,
                    picked: Vec::new(),
                },
            );
        harness.run();
        harness
    }

    fn swatch_nodes(harness: &Harness<'static, Picker>) -> Vec<(String, Rect)> {
        harness
            .query_all_by_role(Role::RadioButton)
            .map(|node| (node.accesskit_node().label().unwrap_or_default(), node.rect()))
            .collect()
    }

    fn swatch_rect(harness: &Harness<'static, Picker>, name: &str) -> Rect {
        harness.get_by_role_and_label(Role::RadioButton, name).rect()
    }

    #[rstest::rstest]
    #[case::german("de", ["Ohne", "Streifen", "Gegenstreifen", "Punkte", "Breite Streifen"])]
    #[case::english("en", ["None", "Stripes", "Reverse stripes", "Dots", "Wide stripes"])]
    fn every_pattern_is_a_radio_button_named_after_it_in_all_order(#[case] locale: &str, #[case] names: [&str; 5]) {
        let harness = picker(locale, TypePattern::Dots);

        let found: Vec<String> = swatch_nodes(&harness).into_iter().map(|(name, _)| name).collect();

        assert_eq!(found, names);
    }

    #[rstest::rstest]
    fn exactly_the_selected_pattern_reports_itself_selected(
        #[values(TypePattern::Plain, TypePattern::Dots, TypePattern::WideStripes)] selected: TypePattern,
    ) {
        let harness = picker("en", selected);

        let states: Vec<(String, Option<Toggled>)> = harness
            .query_all_by_role(Role::RadioButton)
            .map(|node| {
                (
                    node.accesskit_node().label().unwrap_or_default(),
                    node.accesskit_node().toggled(),
                )
            })
            .collect();

        let expected: Vec<(String, Option<Toggled>)> = TypePattern::ALL
            .map(|pattern| {
                let state = if pattern == selected {
                    Toggled::True
                } else {
                    Toggled::False
                };
                (type_patterns::name(pattern), Some(state))
            })
            .into();
        assert_eq!(states, expected);
    }

    #[test]
    fn a_click_picks_the_pattern() {
        let mut harness = picker("en", TypePattern::Plain);

        harness.get_by_role_and_label(Role::RadioButton, "Dots").click();
        harness.run();

        assert_eq!(harness.state().picked, [TypePattern::Dots]);
    }

    #[rstest::rstest]
    #[case::space(egui::Key::Space)]
    #[case::enter(egui::Key::Enter)]
    fn a_key_on_the_focused_swatch_picks_its_pattern(#[case] key: egui::Key) {
        let mut harness = picker("en", TypePattern::Plain);
        harness.get_by_role_and_label(Role::RadioButton, "Stripes").focus();
        harness.run();

        harness.key_press(key);
        harness.run();

        assert_eq!(harness.state().picked, [TypePattern::Stripes]);
    }

    #[test]
    fn every_swatch_is_a_tab_stop_in_order() {
        let mut harness = picker("en", TypePattern::Plain);
        harness.get_by_role_and_label(Role::RadioButton, "None").focus();
        harness.run();
        let mut visited = Vec::new();

        for _ in 0..4 {
            harness.key_press(egui::Key::Tab);
            harness.run();
            visited.push(crate::test_support::focused_name(&harness));
        }

        let expected: Vec<Option<String>> = ["Stripes", "Reverse stripes", "Dots", "Wide stripes"]
            .map(|name| Some(name.to_owned()))
            .into();
        assert_eq!(visited, expected);
    }

    #[test]
    fn a_swatch_is_a_44_point_hit_area_with_a_36_by_24_rounded_grey_rect_in_its_middle() {
        let harness = picker("en", TypePattern::Plain);

        for pattern in TypePattern::ALL {
            let hit = swatch_rect(&harness, &type_patterns::name(pattern));
            assert_eq!(hit.size(), Vec2::splat(44.0), "{pattern:?}");
        }
        let hit = swatch_rect(&harness, "None");
        let grey = filled(&harness, type_patterns::grey(true));
        let body = Rect::from_center_size(hit.center(), vec2(36.0, 24.0));
        assert!(
            grey.contains(&(body, egui::CornerRadius::same(4))),
            "{grey:?} lacks {body:?}"
        );
    }

    /// The ring shapes: rects without fill stroked in `color`.
    fn rings(harness: &Harness<'static, Picker>, color: Color32) -> Vec<(Rect, f32, f32)> {
        shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect) if rect.fill == Color32::TRANSPARENT && rect.stroke.color == color => {
                    Some((rect.rect, f32::from(rect.corner_radius.nw), rect.stroke.width))
                }
                _ => None,
            })
            .collect()
    }

    fn checks(harness: &Harness<'static, Picker>) -> Vec<(Pos2, Color32)> {
        shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(text) if text.galley.text() == CHECK => Some((
                    text.galley.rect.translate(text.pos.to_vec2()).center(),
                    text.galley.job.sections[0].format.color,
                )),
                _ => None,
            })
            .collect()
    }

    #[rstest::rstest]
    fn only_the_selected_swatch_has_a_ring_around_it_and_a_check_in_it(
        #[values(egui::Theme::Dark, egui::Theme::Light)] theme: egui::Theme,
    ) {
        let mut harness = picker("en", TypePattern::Dots);
        harness.ctx.set_theme(theme);
        harness.run();
        let text_color = harness.ctx.style_of(theme).visuals.text_color();
        let hit = swatch_rect(&harness, "Dots");
        let body = Rect::from_center_size(hit.center(), vec2(36.0, 24.0));

        let rings = rings(&harness, text_color);
        let checks = checks(&harness);

        // A 2-point ring 2 points off the 36 × 24 rectangle, its corner grown by the gap: inside the hit area.
        assert_eq!(rings, [(body.expand(2.0), 6.0, 2.0)]);
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert!(checks[0].0.distance(hit.center()) < 1.0, "{checks:?} not at {hit:?}");
        // Black on the neutral grey (`studio_colors::contrast_mark`).
        assert_eq!(checks[0].1, Color32::BLACK);
    }

    /// How many lines and circles of the pattern colour were painted clipped to within `rect` (the pattern's own
    /// painter clip; the lines reach past the swatch, so only their clip tells which swatch they belong to).
    fn pattern_shapes_in(harness: &Harness<'static, Picker>, rect: Rect) -> usize {
        let grey = type_patterns::grey(true);
        let color = type_patterns::color(grey, studio_colors::contrast_mark(grey));
        let own = |shape: &egui::Shape| match shape {
            egui::Shape::LineSegment { stroke, .. } => stroke.color == color,
            egui::Shape::Circle(circle) => circle.fill == color,
            _ => false,
        };
        harness
            .output()
            .shapes
            .iter()
            .filter(|clipped| rect.expand(0.01).contains_rect(clipped.clip_rect))
            .filter(|clipped| own(&clipped.shape))
            .count()
    }

    #[test]
    fn a_patterned_swatch_paints_its_shapes_and_the_plain_one_none() {
        let harness = picker("en", TypePattern::Plain);
        let body = |name: &str| Rect::from_center_size(swatch_rect(&harness, name).center(), vec2(36.0, 24.0));

        assert_eq!(pattern_shapes_in(&harness, body("None")), 0);
        for name in ["Stripes", "Reverse stripes", "Dots", "Wide stripes"] {
            assert_ne!(pattern_shapes_in(&harness, body(name)), 0, "{name}");
        }
    }

    #[test]
    fn a_hovered_swatch_is_highlighted_inside_its_hit_area() {
        let mut harness = picker("en", TypePattern::Plain);
        let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
        assert_eq!(filled_rects(&harness, fill), Vec::new(), "highlighted unhovered");

        harness.get_by_role_and_label(Role::RadioButton, "Dots").hover();
        harness.run();

        let dots = swatch_rect(&harness, "Dots");
        assert_eq!(filled_rects(&harness, fill), [dots.shrink(ICON_HIGHLIGHT_GAP)]);
    }

    #[test]
    fn a_focused_swatch_is_highlighted_inside_its_hit_area() {
        let mut harness = picker("en", TypePattern::Plain);
        let fill = harness.ctx.global_style().visuals.widgets.active.weak_bg_fill;
        assert_eq!(filled_rects(&harness, fill), Vec::new(), "highlighted unfocused");

        harness.get_by_role_and_label(Role::RadioButton, "Dots").focus();
        harness.run();

        let dots = swatch_rect(&harness, "Dots");
        assert_eq!(filled_rects(&harness, fill), [dots.shrink(ICON_HIGHLIGHT_GAP)]);
    }

    #[test]
    fn the_swatches_lie_left_to_right_and_wrap_when_the_row_is_narrow() {
        let wide = picker("en", TypePattern::Plain);
        let rects: Vec<Rect> = swatch_nodes(&wide).into_iter().map(|(_, rect)| rect).collect();
        assert_eq!(rects.len(), TypePattern::ALL.len());
        for pair in rects.windows(2) {
            assert!(pair[0].right() <= pair[1].left(), "{pair:?}");
            assert_eq!(pair[0].top(), pair[1].top());
        }

        let narrow = picker_sized("en", TypePattern::Plain, 150.0);

        let rects: Vec<Rect> = swatch_nodes(&narrow).into_iter().map(|(_, rect)| rect).collect();
        assert!(rects[4].top() >= rects[0].bottom(), "{rects:?}");
    }
}
