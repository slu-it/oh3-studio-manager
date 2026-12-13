//! The colour picker of the studio sheet: one round swatch per studio colour, in palette order, wrapping when the
//! row is too narrow (ADR 0012, ADR 0009).

use egui::accesskit::Role;
use egui::{Align2, FontId, Id, Sense, Stroke, Ui, Vec2, WidgetInfo};
use egui_phosphor::regular::CHECK;
use oh3_core::StudioColor;

use crate::studio_colors;
use crate::style::{BODY, HIGHLIGHT_CORNER, ICON_HIGHLIGHT_GAP, MIN_TOUCH};

/// Diameter of a swatch's filled circle.
const DIAMETER: f32 = 32.0;
/// Width of the selected swatch's ring.
const RING_WIDTH: f32 = 2.0;
/// Space between the circle and the ring.
const RING_GAP: f32 = 2.0;

/// Draws the eight swatches with `selected` marked; returns the colour the user picked this frame, if any.
pub(crate) fn swatches(ui: &mut Ui, id: Id, selected: StudioColor) -> Option<StudioColor> {
    ui.horizontal_wrapped(|ui| {
        let mut picked = None;
        for color in StudioColor::ALL {
            if swatch(ui, id.with(color.key()), color, color == selected) {
                picked = Some(color);
            }
        }
        picked
    })
    .inner
}

/// One swatch in a `MIN_TOUCH` square hit area; reports itself as a radio button, `selected` or not, and returns
/// whether it was clicked (Space and Enter click it while it has the focus).
fn swatch(ui: &mut Ui, id: Id, color: StudioColor, selected: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(MIN_TOUCH), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    let name = studio_colors::name(color);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, &name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        // The rows' icon-button highlight; the ring goes on top of it.
        if response.hovered() || response.has_focus() {
            let highlight = ui.style().interact(&response).weak_bg_fill;
            painter.rect_filled(rect.shrink(ICON_HIGHLIGHT_GAP), HIGHLIGHT_CORNER, highlight);
        }
        let center = rect.center();
        let fill = studio_colors::fill(color, ui.visuals().dark_mode);
        studio_colors::dot(painter, center, DIAMETER, fill);
        if selected {
            let radius = DIAMETER / 2.0 + RING_GAP + RING_WIDTH / 2.0;
            painter.circle_stroke(center, radius, Stroke::new(RING_WIDTH, ui.visuals().text_color()));
            let mark = studio_colors::contrast_mark(fill);
            painter.text(center, Align2::CENTER_CENTER, CHECK, FontId::proportional(BODY), mark);
        }
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{ICON_HIGHLIGHT_GAP, MIN_TOUCH};
    use crate::test_support::{filled_circles, filled_rects, shapes};
    use egui::accesskit::{Role, Toggled};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable};

    /// The swatches with `selected` marked, and every colour picked so far.
    struct Picker {
        selected: StudioColor,
        picked: Vec<StudioColor>,
    }

    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    fn picker(locale: &str, selected: StudioColor) -> Harness<'static, Picker> {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, picker: &mut Picker| {
                    picker
                        .picked
                        .extend(swatches(ui, Id::unique("picker"), picker.selected));
                },
                Picker {
                    selected,
                    picked: Vec::new(),
                },
            );
        harness.run();
        harness
    }

    /// The swatches' accessible names and rects, in the order they were added.
    fn swatch_nodes(harness: &Harness<'static, Picker>) -> Vec<(String, egui::Rect)> {
        harness
            .query_all_by_role(Role::RadioButton)
            .map(|node| (node.accesskit_node().label().unwrap_or_default(), node.rect()))
            .collect()
    }

    #[rstest::rstest]
    #[case::german("de", ["Rot", "Orange", "Gelb", "Grün", "Türkis", "Blau", "Lila", "Pink"])]
    #[case::english("en", ["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink"])]
    fn every_colour_is_a_radio_button_named_after_it_in_palette_order(#[case] locale: &str, #[case] names: [&str; 8]) {
        let harness = picker(locale, StudioColor::Blue);

        let found: Vec<String> = swatch_nodes(&harness).into_iter().map(|(name, _)| name).collect();

        assert_eq!(found, names);
    }

    #[rstest::rstest]
    fn exactly_the_selected_colour_reports_itself_selected(
        #[values(StudioColor::Red, StudioColor::Yellow, StudioColor::Pink)] selected: StudioColor,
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

        let expected: Vec<(String, Option<Toggled>)> = StudioColor::ALL
            .map(|color| {
                let state = if color == selected {
                    Toggled::True
                } else {
                    Toggled::False
                };
                (studio_colors::name(color), Some(state))
            })
            .into();
        assert_eq!(states, expected);
    }

    #[test]
    fn a_click_picks_the_colour() {
        let mut harness = picker("en", StudioColor::Blue);

        harness.get_by_role_and_label(Role::RadioButton, "Green").click();
        harness.run();

        assert_eq!(harness.state().picked, [StudioColor::Green]);
    }

    #[rstest::rstest]
    #[case::space(egui::Key::Space)]
    #[case::enter(egui::Key::Enter)]
    fn a_key_on_the_focused_swatch_picks_its_colour(#[case] key: egui::Key) {
        let mut harness = picker("en", StudioColor::Blue);
        harness.get_by_role_and_label(Role::RadioButton, "Teal").focus();
        harness.run();

        harness.key_press(key);
        harness.run();

        assert_eq!(harness.state().picked, [StudioColor::Teal]);
    }

    fn swatch_rect(harness: &Harness<'static, Picker>, name: &str) -> egui::Rect {
        harness.get_by_role_and_label(Role::RadioButton, name).rect()
    }

    #[rstest::rstest]
    #[case::dark(egui::Theme::Dark)]
    #[case::light(egui::Theme::Light)]
    fn every_swatch_is_a_32_point_circle_of_its_fill_centred_in_its_hit_area(#[case] theme: egui::Theme) {
        let mut harness = picker("en", StudioColor::Blue);
        harness.ctx.set_theme(theme);
        harness.run();

        for color in StudioColor::ALL {
            let fill = studio_colors::fill(color, theme == egui::Theme::Dark);
            let centre = swatch_rect(&harness, &studio_colors::name(color)).center();
            assert_eq!(filled_circles(&harness, fill), [(centre, 32.0)], "{color:?}");
        }
    }

    /// The circles painted as a ring (no fill) in `color`: their centres, radii and stroke widths.
    fn rings(harness: &Harness<'static, Picker>, color: egui::Color32) -> Vec<(egui::Pos2, f32, f32)> {
        shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::Circle(circle)
                    if circle.fill == egui::Color32::TRANSPARENT && circle.stroke.color == color =>
                {
                    Some((circle.center, circle.radius, circle.stroke.width))
                }
                _ => None,
            })
            .collect()
    }

    /// The centres and colours of the painted check marks.
    fn checks(harness: &Harness<'static, Picker>) -> Vec<(egui::Pos2, egui::Color32)> {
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
    #[case::white_on_blue(StudioColor::Blue, egui::Color32::WHITE)]
    #[case::near_black_on_yellow(StudioColor::Yellow, egui::Color32::from_rgb(0x1C, 0x1C, 0x1E))]
    fn only_the_selected_swatch_has_a_ring_around_it_and_a_check_in_it(
        #[case] selected: StudioColor,
        #[case] mark: egui::Color32,
        #[values(egui::Theme::Dark, egui::Theme::Light)] theme: egui::Theme,
    ) {
        let mut harness = picker("en", selected);
        harness.ctx.set_theme(theme);
        harness.run();
        let text_color = harness.ctx.style_of(theme).visuals.text_color();
        let centre = swatch_rect(&harness, &studio_colors::name(selected)).center();

        let rings = rings(&harness, text_color);
        let checks = checks(&harness);

        // A 2-point ring 2 points off the 32-point circle: from 18 to 20 points out, inside the 44-point hit area.
        assert_eq!(rings, [(centre, 19.0, 2.0)]);
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert!(checks[0].0.distance(centre) < 1.0, "{checks:?} not at {centre:?}");
        assert_eq!(checks[0].1, mark);
    }

    #[test]
    fn a_hovered_swatch_is_highlighted_inside_its_hit_area() {
        let mut harness = picker("en", StudioColor::Blue);
        let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
        assert_eq!(filled_rects(&harness, fill), Vec::new(), "highlighted unhovered");

        harness.get_by_role_and_label(Role::RadioButton, "Teal").hover();
        harness.run();

        let teal = swatch_rect(&harness, "Teal");
        assert_eq!(filled_rects(&harness, fill), [teal.shrink(ICON_HIGHLIGHT_GAP)]);
    }

    #[test]
    fn a_focused_swatch_is_highlighted_inside_its_hit_area() {
        let mut harness = picker("en", StudioColor::Blue);
        let fill = harness.ctx.global_style().visuals.widgets.active.weak_bg_fill;
        assert_eq!(filled_rects(&harness, fill), Vec::new(), "highlighted unfocused");

        harness.get_by_role_and_label(Role::RadioButton, "Teal").focus();
        harness.run();

        let teal = swatch_rect(&harness, "Teal");
        assert_eq!(filled_rects(&harness, fill), [teal.shrink(ICON_HIGHLIGHT_GAP)]);
    }

    #[test]
    fn every_swatch_is_at_least_44_square_and_they_lie_left_to_right() {
        let harness = picker("de", StudioColor::Blue);

        let rects: Vec<egui::Rect> = swatch_nodes(&harness).into_iter().map(|(_, rect)| rect).collect();

        assert_eq!(rects.len(), StudioColor::ALL.len());
        for rect in &rects {
            assert!(rect.width() >= MIN_TOUCH && rect.height() >= MIN_TOUCH, "{rect:?}");
        }
        for pair in rects.windows(2) {
            assert!(pair[0].right() <= pair[1].left(), "{pair:?}");
        }
    }
}
