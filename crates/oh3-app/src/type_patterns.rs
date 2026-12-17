//! The patterns an entry type is drawn with on calendar blocks, chips and previews (ADR 0015).

use egui::{Color32, Pos2, Rect, pos2};
use oh3_core::TypePattern;
use rust_i18n::t;

/// The pattern's name in the current language.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the type sheet's picker and the list use it (ADR 0015, P3)")
)]
pub(crate) fn name(pattern: TypePattern) -> String {
    // Literal keys, so the locale file's keys can be found by searching the code.
    let name = match pattern {
        TypePattern::Plain => t!("pattern.plain"),
        TypePattern::Stripes => t!("pattern.stripes"),
        TypePattern::ReverseStripes => t!("pattern.reverse_stripes"),
        TypePattern::Dots => t!("pattern.dots"),
        TypePattern::WideStripes => t!("pattern.wide_stripes"),
    };
    name.into_owned()
}

/// Where a striped block's stripes may go: `rect` shrunk so that the rect's corners stay inside its rounded corners of
/// `radius` (an axis-aligned clip does not follow them) and a stripe `width` wide does not reach the edge.
pub(crate) fn stripe_clip(rect: Rect, radius: f32, width: f32) -> Rect {
    rect.shrink(radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2) + width / 2.0)
}

/// The centre lines of 45° stripes rising to the right, `spacing` apart measured across them, covering `rect` (they
/// reach past it; the caller clips).
pub(crate) fn stripes(rect: Rect, spacing: f32) -> Vec<[Pos2; 2]> {
    // A line rising at 45° keeps x + y: from the top left corner's sum to the bottom right corner's.
    let step = spacing * std::f32::consts::SQRT_2;
    let (first, last) = (rect.left() + rect.top(), rect.right() + rect.bottom());
    std::iter::successors(Some(first), |sum| Some(sum + step))
        .take_while(|&sum| sum < last + step)
        .map(|sum| {
            [
                pos2(sum - rect.bottom(), rect.bottom()),
                pos2(sum - rect.top(), rect.top()),
            ]
        })
        .collect()
}

/// How far a stripe's colour moves from the fill, away from the mark.
const STRIPE_TINT: f32 = 0.4;

/// The stripes' colour: the fill moved away from `mark` (toward white under black text, toward black under white), so
/// text crossing a stripe contrasts at least as much as on the fill. `mark` is `contrast_mark`'s, so black or white.
pub(crate) fn stripe_color(fill: Color32, mark: Color32) -> Color32 {
    let away = if mark == Color32::BLACK {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    fill.lerp_to_gamma(away, STRIPE_TINT)
}

#[cfg(test)]
mod tests;
