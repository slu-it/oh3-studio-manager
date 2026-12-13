//! The touch-ready look (ADR 0009): text sizes, minimum hit areas and spacing, and the icon font. Views take their
//! sizes from the constants here.

use egui::{FontId, TextStyle, vec2};

/// Width of the sidebar, in points.
pub(crate) const SIDEBAR_WIDTH: f32 = 280.0;
/// Height of a top-level sidebar row.
pub(crate) const ROW_HEIGHT: f32 = 48.0;
/// Height of a submenu row.
pub(crate) const SUB_ROW_HEIGHT: f32 = 44.0;
/// Smallest width and height of anything the user taps (Apple HIG).
pub(crate) const MIN_TOUCH: f32 = 44.0;
/// Body and button text.
pub(crate) const BODY: f32 = 17.0;
/// Page titles.
pub(crate) const TITLE: f32 = 28.0;
/// Secondary text.
pub(crate) const SMALL: f32 = 13.0;
/// Technical text (error details).
const MONOSPACE: f32 = 15.0;

/// Applies the touch-ready style to both themes and installs the Phosphor icon font. Called once at startup; view
/// tests call it the same way.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, FontId::proportional(BODY)),
            (TextStyle::Button, FontId::proportional(BODY)),
            (TextStyle::Heading, FontId::proportional(TITLE)),
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Monospace, FontId::monospace(MONOSPACE)),
        ]
        .into();
        let spacing = &mut style.spacing;
        spacing.interact_size = vec2(MIN_TOUCH, MIN_TOUCH);
        spacing.button_padding = vec2(14.0, 8.0);
        spacing.item_spacing = vec2(12.0, 10.0);
        spacing.icon_width = 22.0;
        spacing.icon_width_inner = 12.0;
        spacing.icon_spacing = 8.0;
    });
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_sets_the_touch_sizes_in_both_themes() {
        let ctx = egui::Context::default();

        apply(&ctx);

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(theme);
            let size = |text_style: TextStyle| style.text_styles[&text_style].size;
            assert_eq!(
                [
                    size(TextStyle::Body),
                    size(TextStyle::Button),
                    size(TextStyle::Heading),
                    size(TextStyle::Small),
                    size(TextStyle::Monospace),
                ],
                [BODY, BODY, TITLE, SMALL, MONOSPACE],
                "{theme:?}"
            );
            assert_eq!(style.spacing.interact_size, vec2(MIN_TOUCH, MIN_TOUCH), "{theme:?}");
        }
    }

    #[test]
    fn apply_installs_the_phosphor_icons() {
        let ctx = egui::Context::default();
        let caret = egui_phosphor::regular::CARET_RIGHT.chars().next().unwrap();

        apply(&ctx);
        // New fonts take effect with the next pass; its font texture is not uploaded anywhere.
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();

        assert!(ctx.fonts_mut(|fonts| fonts.has_glyph(&FontId::proportional(BODY), caret)));
    }
}
