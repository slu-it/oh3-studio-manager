//! The RGB values of the eight studio colours, one light and one dark value each (ADR 0012), their translated names,
//! the mark that stays readable on them, and the dot that shows a studio's colour.

use egui::{Color32, Pos2};
use oh3_core::StudioColor;
use rust_i18n::t;

/// The colour's fill in the light (`dark == false`) or the dark theme.
pub(crate) fn fill(color: StudioColor, dark: bool) -> Color32 {
    // iOS-like system colours (light, dark); red is `style::destructive`, pinned by a test.
    let (light, dark_value) = match color {
        StudioColor::Red => ([0xFF, 0x3B, 0x30], [0xFF, 0x45, 0x3A]),
        StudioColor::Orange => ([0xFF, 0x95, 0x00], [0xFF, 0x9F, 0x0A]),
        StudioColor::Yellow => ([0xFF, 0xCC, 0x00], [0xFF, 0xD6, 0x0A]),
        StudioColor::Green => ([0x34, 0xC7, 0x59], [0x30, 0xD1, 0x58]),
        StudioColor::Teal => ([0x30, 0xB0, 0xC7], [0x40, 0xC8, 0xE0]),
        StudioColor::Blue => ([0x00, 0x7A, 0xFF], [0x0A, 0x84, 0xFF]),
        StudioColor::Purple => ([0xAF, 0x52, 0xDE], [0xBF, 0x5A, 0xF2]),
        StudioColor::Pink => ([0xE5, 0x39, 0x9E], [0xF2, 0x5A, 0xB4]),
    };
    let [r, g, b] = if dark { dark_value } else { light };
    Color32::from_rgb(r, g, b)
}

/// The colour's name in the current language.
pub(crate) fn name(color: StudioColor) -> String {
    // Literal keys, so the locale file's keys can be found by searching the code.
    let name = match color {
        StudioColor::Red => t!("color.red"),
        StudioColor::Orange => t!("color.orange"),
        StudioColor::Yellow => t!("color.yellow"),
        StudioColor::Green => t!("color.green"),
        StudioColor::Teal => t!("color.teal"),
        StudioColor::Blue => t!("color.blue"),
        StudioColor::Purple => t!("color.purple"),
        StudioColor::Pink => t!("color.pink"),
    };
    name.into_owned()
}

/// Relative luminance above which a mark on a fill is drawn dark instead of white.
const LIGHT_FILL: f32 = 0.5;

/// The colour of a mark (the swatch's check) on `fill`: near-black on fills with a WCAG relative luminance above
/// 0.5 (of the palette only yellow), white on the others.
pub(crate) fn contrast_mark(fill: Color32) -> Color32 {
    mark_for(relative_luminance(fill))
}

/// The mark's colour on a fill of this relative luminance: near-black above [`LIGHT_FILL`], else white.
fn mark_for(luminance: f32) -> Color32 {
    if luminance > LIGHT_FILL {
        Color32::from_rgb(0x1C, 0x1C, 0x1E)
    } else {
        Color32::WHITE
    }
}

/// WCAG 2 relative luminance of an sRGB colour, 0 (black) to 1 (white).
fn relative_luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let c = f32::from(channel) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

/// Paints a filled dot of `diameter` centred on `center`.
pub(crate) fn dot(painter: &egui::Painter, center: Pos2, diameter: f32, fill: Color32) {
    painter.circle_filled(center, diameter / 2.0, fill);
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [bool; 2] = [false, true];

    #[test]
    fn every_colour_has_another_fill_in_the_dark_theme() {
        for color in StudioColor::ALL {
            assert_ne!(fill(color, false), fill(color, true), "{color:?}");
        }
    }

    #[test]
    fn the_eight_fills_differ_within_each_theme() {
        for dark in THEMES {
            let fills: std::collections::HashSet<_> = StudioColor::ALL.map(|color| fill(color, dark)).into();
            assert_eq!(fills.len(), StudioColor::ALL.len(), "dark: {dark}");
        }
    }

    #[test]
    fn red_is_the_destructive_red_of_each_theme() {
        for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
            assert_eq!(
                fill(StudioColor::Red, visuals.dark_mode),
                crate::style::destructive(&visuals),
                "dark: {}",
                visuals.dark_mode
            );
        }
    }

    // WCAG 2's reference values: the channel weights, a dark grey on the linear segment, mid grey on the curve.
    #[rstest::rstest]
    #[case::black(Color32::BLACK, 0.0)]
    #[case::white(Color32::WHITE, 1.0)]
    #[case::red(Color32::from_rgb(255, 0, 0), 0.2126)]
    #[case::green(Color32::from_rgb(0, 255, 0), 0.7152)]
    #[case::blue(Color32::from_rgb(0, 0, 255), 0.0722)]
    #[case::dark_grey(Color32::from_rgb(10, 10, 10), 0.003_035)]
    #[case::mid_grey(Color32::from_rgb(128, 128, 128), 0.215_86)]
    fn relative_luminance_follows_wcag(#[case] color: Color32, #[case] expected: f32) {
        let luminance = relative_luminance(color);

        assert!(
            (luminance - expected).abs() < 1e-4,
            "{luminance} for {color:?}, not {expected}"
        );
    }

    #[test]
    fn the_mark_turns_dark_only_above_half_luminance() {
        let near_black = Color32::from_rgb(0x1C, 0x1C, 0x1E);

        assert_eq!(mark_for(LIGHT_FILL), Color32::WHITE, "at the threshold");
        assert_eq!(mark_for(LIGHT_FILL + f32::EPSILON), near_black, "just above");
    }

    #[test]
    fn the_mark_is_dark_on_yellow_and_white_on_the_other_colours() {
        let near_black = Color32::from_rgb(0x1C, 0x1C, 0x1E);
        for dark in THEMES {
            for color in StudioColor::ALL {
                let expected = if color == StudioColor::Yellow {
                    near_black
                } else {
                    Color32::WHITE
                };
                assert_eq!(contrast_mark(fill(color, dark)), expected, "{color:?}, dark: {dark}");
            }
        }
    }

    // Orange and Pink are the same word in both languages, so the names are compared with the palette's table.
    #[rstest::rstest]
    #[case::german("de", ["Rot", "Orange", "Gelb", "Grün", "Türkis", "Blau", "Lila", "Pink"])]
    #[case::english("en", ["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink"])]
    fn every_colour_has_its_name_in_the_language(#[case] locale: &str, #[case] expected: [&str; 8]) {
        // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
        rust_i18n::set_locale(locale);

        assert_eq!(StudioColor::ALL.map(name), expected);
    }
}
