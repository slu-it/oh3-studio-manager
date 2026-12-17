//! The patterns an entry type is drawn with on calendar blocks, chips and previews (ADR 0015): their geometry, their
//! colour and their translated names. Nothing here assumes a calendar block: a swatch or a legend paints the same way.

use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};
use oh3_core::TypePattern;
use rust_i18n::t;

use crate::studio_colors::contrast_mark;
use crate::style::{DOT_RADIUS, DOT_SPACING, STRIPE_SPACING, STRIPE_WIDTH, WIDE_STRIPE_SPACING, WIDE_STRIPE_WIDTH};

/// The pattern's name in the current language.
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

/// Where a pattern's shapes may go: `rect` shrunk so that the rect's corners stay inside its rounded corners of
/// `radius` (an axis-aligned clip does not follow them) and a line half its width, or a dot its radius, does not reach
/// the edge.
pub(crate) fn clip(rect: Rect, radius: f32, pattern: TypePattern) -> Rect {
    let own = match pattern {
        TypePattern::Plain => 0.0,
        TypePattern::Stripes | TypePattern::ReverseStripes => STRIPE_WIDTH / 2.0,
        TypePattern::WideStripes => WIDE_STRIPE_WIDTH / 2.0,
        TypePattern::Dots => DOT_RADIUS,
    };
    rect.shrink(corner_inset(radius) + own)
}

/// How far a rounded corner of `radius` cuts into the rect's corner point along each axis.
fn corner_inset(radius: f32) -> f32 {
    radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2)
}

/// The centre lines of 45° stripes, `spacing` apart measured across them, covering `rect` (they reach past it; the
/// caller clips), the first through the rect's corner where they start (top left rising, bottom left falling). Rising
/// to the right, or, when not `rising`, falling to the right.
#[cfg(test)]
pub(crate) fn lines(rect: Rect, spacing: f32, rising: bool) -> Vec<[Pos2; 2]> {
    lines_through(rect, spacing, rising, None)
}

/// The centre lines of 45° stripes, `spacing` apart measured across them, covering `rect` (they reach past it; the
/// caller clips), rising to the right or, when not `rising`, falling to the right. One passes through `through` if
/// given, else through the corner where they start (top left rising, bottom left falling).
fn lines_through(rect: Rect, spacing: f32, rising: bool, through: Option<Pos2>) -> Vec<[Pos2; 2]> {
    let step = spacing * std::f32::consts::SQRT_2;
    // The value the first line keeps: the starting corner's, or moved back by whole steps from the line through
    // `through` to the last one at or before the corner's.
    let from =
        |corner: f32, kept: Option<f32>| kept.map_or(corner, |kept| kept - ((kept - corner) / step).ceil() * step);
    if rising {
        // A line rising at 45° keeps x + y: from the top left corner's sum to the bottom right corner's.
        let (first, last) = (
            from(rect.left() + rect.top(), through.map(|point| point.x + point.y)),
            rect.right() + rect.bottom(),
        );
        (0..line_count(first, last, step))
            .map(|n| first + f32::from(n) * step)
            .map(|sum| {
                [
                    pos2(sum - rect.bottom(), rect.bottom()),
                    pos2(sum - rect.top(), rect.top()),
                ]
            })
            .collect()
    } else {
        // A line falling at 45° keeps x − y: from the bottom left corner's difference to the top right corner's.
        let (first, last) = (
            from(rect.left() - rect.bottom(), through.map(|point| point.x - point.y)),
            rect.right() - rect.top(),
        );
        (0..line_count(first, last, step))
            .map(|n| first + f32::from(n) * step)
            .map(|keep| {
                [
                    pos2(keep + rect.top(), rect.top()),
                    pos2(keep + rect.bottom(), rect.bottom()),
                ]
            })
            .collect()
    }
}

/// The centres of the dots of a hex grid with `spacing` between neighbours, the first at `rect`'s top left, as many as
/// have their centre within `rect`.
#[cfg(test)]
pub(crate) fn dots(rect: Rect, spacing: f32) -> Vec<Pos2> {
    dots_within(rect, spacing, rect)
}

/// The centres of the dots of a hex grid with `spacing` between neighbours, the first at `rect`'s top left, that lie
/// within `rect` and `visible`, found without going through the dots outside `visible`: the grid stays anchored at
/// `rect`'s top left, whatever `visible` is.
pub(crate) fn dots_within(rect: Rect, spacing: f32, visible: Rect) -> Vec<Pos2> {
    let row_step = spacing * HEX_ROW;
    let first_row = first_index((visible.top() - rect.top()) / row_step);
    let rows = (first_row..=u16::MAX).map(|row| (row, rect.top() + f32::from(row) * row_step));
    rows.take_while(|&(_, y)| y <= rect.bottom() && y <= visible.bottom())
        .flat_map(|(row, y)| {
            let start = rect.left() + if row % 2 == 1 { spacing / 2.0 } else { 0.0 };
            let first_column = first_index((visible.left() - start) / spacing);
            let columns = (first_column..=u16::MAX).map(move |column| start + f32::from(column) * spacing);
            columns
                .take_while(|&x| x <= rect.right() && x <= visible.right())
                .map(move |x| pos2(x, y))
        })
        .filter(|at| visible.contains(*at))
        .collect()
}

/// The index of the first row or column at or after a position given in steps from the first one, never before it.
fn first_index(steps: f32) -> u16 {
    to_index(steps.floor())
}

/// How many lines `step` apart, the first at `first`, lie before `last + step`: one more than the whole steps from
/// `first` to `last`, as the line one step past `last` would touch nothing.
fn line_count(first: f32, last: f32, step: f32) -> u16 {
    to_index(((last - first) / step + 1.0).ceil())
}

/// `whole` (a whole number) as an index, 0 when negative. A float to integer cast saturates, so an infinite or huge
/// value gives `u16::MAX`, which the callers' inclusive ranges end at without overflowing.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_index(whole: f32) -> u16 {
    whole.max(0.0) as u16
}

/// The distance of two rows of a hex grid, in spacings: √3 / 2.
const HEX_ROW: f32 = 0.866_025_4;

/// How far a pattern's colour moves from the fill, away from the mark.
const PATTERN_TINT: f32 = 0.4;

/// The pattern's colour: the fill moved away from `mark` (toward white under black text, toward black under white), so
/// text crossing the pattern contrasts at least as much as on the fill. `mark` is `contrast_mark`'s, so black or white.
pub(crate) fn color(fill: Color32, mark: Color32) -> Color32 {
    let away = if mark == Color32::BLACK {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    fill.lerp_to_gamma(away, PATTERN_TINT)
}

/// Paints `pattern` in `color` over `rect`, a shape with corners rounded by `corner`; nothing for plain. Of the dots only
/// those `painter`'s clip rect shows are worked out, so a tall block scrolled mostly out of view costs little; lines are
/// few and are cut by the painter.
pub(crate) fn paint(painter: &Painter, rect: Rect, corner: f32, pattern: TypePattern, color: Color32) {
    paint_through(painter, rect, corner, pattern, color, None);
}

/// [`paint()`], with one line of a line pattern through `through` if given instead of the clip's starting corner.
fn paint_through(
    painter: &Painter,
    rect: Rect,
    corner: f32,
    pattern: TypePattern,
    color: Color32,
    through: Option<Pos2>,
) {
    let (spacing, width, rising) = match pattern {
        TypePattern::Plain => return,
        TypePattern::Dots => {
            // A dot is whole wherever its centre is: only the rounded corners limit it.
            let painter = painter.with_clip_rect(clip(rect, corner, TypePattern::Plain).intersect(painter.clip_rect()));
            let visible = painter.clip_rect().expand(DOT_RADIUS);
            for centre in dots_within(clip(rect, corner, pattern), DOT_SPACING, visible) {
                painter.circle_filled(centre, DOT_RADIUS, color);
            }
            return;
        }
        TypePattern::Stripes => (STRIPE_SPACING, STRIPE_WIDTH, true),
        TypePattern::ReverseStripes => (STRIPE_SPACING, STRIPE_WIDTH, false),
        TypePattern::WideStripes => (WIDE_STRIPE_SPACING, WIDE_STRIPE_WIDTH, true),
    };
    let clip = clip(rect, corner, pattern);
    let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
    let stroke = Stroke::new(width, color);
    for segment in lines_through(clip, spacing, rising, through) {
        painter.line_segment(segment, stroke);
    }
}

/// The neutral grey of the type swatches in the light theme: iOS system grey; the same in both themes.
const GREY_LIGHT: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
/// The neutral grey of the type swatches in the dark theme: iOS system grey; the same in both themes.
const GREY_DARK: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);

/// The neutral grey of the type swatches in a theme.
pub(crate) fn grey(dark: bool) -> Color32 {
    if dark { GREY_DARK } else { GREY_LIGHT }
}

/// A type swatch over `rect` with corners rounded by `corner`: the neutral grey of the theme with `pattern` on it. A
/// line pattern has a line through the swatch's centre, so even wide stripes show a whole band in a swatch this small.
pub(crate) fn swatch(painter: &Painter, rect: Rect, corner: f32, pattern: TypePattern, dark: bool) {
    let grey = grey(dark);
    painter.rect_filled(rect, corner, grey);
    paint_through(
        painter,
        rect,
        corner,
        pattern,
        color(grey, contrast_mark(grey)),
        Some(rect.center()),
    );
}

#[cfg(test)]
mod tests;
