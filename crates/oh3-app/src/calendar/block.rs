//! One booking block: its text, its stripes, how a screen reader names it, and painting it as a button of its own.

use egui::{Color32, Pos2, Rect, pos2};
use oh3_core::BookingDetails;
use rust_i18n::t;

/// The text a block shows below its type: the title, else the customer's name, else nothing.
pub(crate) fn main_text(details: &BookingDetails) -> Option<&str> {
    [details.title(), details.customer_name()]
        .into_iter()
        .find(|text| !text.is_empty())
}

/// The block's accessible name: "<main text>, 10:00–12:00, <studio>" and ", <type>" when typed; without a main text,
/// "Termin" / "Booking".
pub(crate) fn accessible_label(main: Option<&str>, time: &str, studio: &str, kind: Option<&str>) -> String {
    let text = main.map_or_else(|| t!("calendar.booking").into_owned(), str::to_owned);
    let label = match kind {
        Some(kind) => t!(
            "calendar.block_typed",
            text = text,
            time = time,
            studio = studio,
            kind = kind
        ),
        None => t!("calendar.block", text = text, time = time, studio = studio),
    };
    label.into_owned()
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

/// How far a stripe's colour moves from the fill toward the mark.
const STRIPE_TINT: f32 = 0.25;

/// The stripes' colour: the fill a quarter of the way toward the mark that is readable on it.
pub(crate) fn stripe_color(fill: Color32, mark: Color32) -> Color32 {
    fill.lerp_to_gamma(mark, STRIPE_TINT)
}

#[cfg(test)]
mod tests;
