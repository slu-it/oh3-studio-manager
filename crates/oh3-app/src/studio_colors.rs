//! The RGB values of the eight studio colours, one light and one dark value each (ADR 0012), their translated names,
//! the mark that stays readable on them (chosen by APCA contrast), and the dot that shows a studio's colour.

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

/// The colour of a mark (the swatch's check, a calendar block's text) on `fill`: black or white, whichever has the
/// larger APCA contrast |Lc| with it (ADR 0021), black on a tie. White on red, blue, purple, pink and the light teal;
/// black on orange, yellow, green and the dark teal; at least |Lc| 55 on all of them.
pub(crate) fn contrast_mark(fill: Color32) -> Color32 {
    if apca_lc(Color32::BLACK, fill).abs() >= apca_lc(Color32::WHITE, fill).abs() {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Exponent of the simple gamma APCA uses for a channel's luminance (no sRGB piecewise curve).
const APCA_GAMMA: f32 = 2.4;
/// APCA's luminance weights of the red, green and blue channels.
const APCA_CHANNEL_WEIGHTS: [f32; 3] = [0.212_672_9, 0.715_152_2, 0.072_175];
/// Below this luminance APCA lifts the value softly towards it (the black clamp).
const APCA_BLACK_THRESHOLD: f32 = 0.022;
/// Exponent of the black clamp's lift.
const APCA_BLACK_EXPONENT: f32 = 1.414;
/// Luminances closer than this have no contrast.
const APCA_DELTA_MIN: f32 = 0.0005;
/// Exponent of the background luminance for dark text on a light background (normal polarity).
const APCA_NORMAL_BACKGROUND: f32 = 0.56;
/// Exponent of the text luminance for dark text on a light background.
const APCA_NORMAL_TEXT: f32 = 0.57;
/// Exponent of the background luminance for light text on a dark background (reverse polarity).
const APCA_REVERSE_BACKGROUND: f32 = 0.65;
/// Exponent of the text luminance for light text on a dark background.
const APCA_REVERSE_TEXT: f32 = 0.62;
/// Scale applied to the difference of the powered luminances.
const APCA_SCALE: f32 = 1.14;
/// Differences with a smaller magnitude than this count as no contrast.
const APCA_LOW_CLIP: f32 = 0.1;
/// Offset subtracted from (added to, in reverse polarity) the scaled difference before it becomes a percentage.
const APCA_OFFSET: f32 = 0.027;

/// APCA luminance (Y) of an sRGB colour with the soft black clamp.
fn apca_luminance(color: Color32) -> f32 {
    let [r, g, b] = [color.r(), color.g(), color.b()];
    let [wr, wg, wb] = APCA_CHANNEL_WEIGHTS;
    let channel = |value: u8| (f32::from(value) / 255.0).powf(APCA_GAMMA);
    let y = wr * channel(r) + wg * channel(g) + wb * channel(b);
    if y < APCA_BLACK_THRESHOLD {
        y + (APCA_BLACK_THRESHOLD - y).powf(APCA_BLACK_EXPONENT)
    } else {
        y
    }
}

/// Signed APCA 0.0.98G-4g lightness contrast Lc of `text` on `background`: positive for dark text on a light
/// background, negative for light on dark, 0 where there is none.
pub(crate) fn apca_lc(text: Color32, background: Color32) -> f32 {
    let (yt, yb) = (apca_luminance(text), apca_luminance(background));
    if (yb - yt).abs() < APCA_DELTA_MIN {
        return 0.0;
    }
    if yb > yt {
        let s = (yb.powf(APCA_NORMAL_BACKGROUND) - yt.powf(APCA_NORMAL_TEXT)) * APCA_SCALE;
        if s < APCA_LOW_CLIP {
            0.0
        } else {
            (s - APCA_OFFSET) * 100.0
        }
    } else {
        let s = (yb.powf(APCA_REVERSE_BACKGROUND) - yt.powf(APCA_REVERSE_TEXT)) * APCA_SCALE;
        if s > -APCA_LOW_CLIP {
            0.0
        } else {
            (s + APCA_OFFSET) * 100.0
        }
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

/// WCAG 2 contrast ratio of two colours, 1 to 21.
pub(crate) fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (a, b) = (relative_luminance(a), relative_luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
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

    // Reference values of the APCA reference implementation (apca-w3 0.1.9, README).
    #[rstest::rstest]
    #[case::grey_on_white(Color32::from_rgb(0x88, 0x88, 0x88), Color32::WHITE, 63.056)]
    #[case::white_on_grey(Color32::WHITE, Color32::from_rgb(0x88, 0x88, 0x88), -68.541)]
    #[case::black_on_white(Color32::BLACK, Color32::WHITE, 106.04)]
    #[case::white_on_black(Color32::WHITE, Color32::BLACK, -107.88)]
    fn apca_lc_follows_the_reference(#[case] text: Color32, #[case] background: Color32, #[case] expected: f32) {
        let lc = apca_lc(text, background);

        assert!(
            (lc - expected).abs() < 0.01,
            "{lc} for {text:?} on {background:?}, not {expected}"
        );
    }

    // The teal cases decide `>=` against a bias: white 55.0 against black 54.1 in light, black in dark.
    #[rstest::rstest]
    #[case::blue_light(StudioColor::Blue, false, Color32::WHITE)]
    #[case::orange_light(StudioColor::Orange, false, Color32::BLACK)]
    #[case::teal_light(StudioColor::Teal, false, Color32::WHITE)]
    #[case::teal_dark(StudioColor::Teal, true, Color32::BLACK)]
    fn the_mark_is_whichever_of_black_and_white_has_more_apca_contrast(
        #[case] color: StudioColor,
        #[case] dark: bool,
        #[case] expected: Color32,
    ) {
        assert_eq!(contrast_mark(fill(color, dark)), expected);
    }

    // APCA asks |Lc| 50 for small text; the calendar's block text is small. The lowest is teal in the light theme, Lc 55
    // (WCAG 2 would have picked black on blue at Lc 38).
    #[test]
    fn the_mark_on_every_fill_reaches_the_contrast_for_small_text() {
        for dark in THEMES {
            for color in StudioColor::ALL {
                let fill = fill(color, dark);
                let lc = apca_lc(contrast_mark(fill), fill).abs();
                assert!(lc >= 50.0, "{lc:.1} on {color:?}, dark: {dark}");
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
