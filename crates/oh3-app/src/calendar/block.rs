//! One entry block: its text, its stripes, how a screen reader names it, and painting it as a button of its own.

use egui::accesskit::Role;
use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, TextStyle, TextWrapMode, WidgetInfo, WidgetText, pos2};
use oh3_core::EntryLink;
use rust_i18n::t;

use crate::app::directory::Directory;
use crate::studio_colors::contrast_mark;
use crate::style::{BLOCK_CORNER, FADED_OPACITY, STRIPE_SPACING, STRIPE_WIDTH};

/// Space between a block's edges and its text.
pub(crate) const TEXT_PADDING: egui::Vec2 = egui::vec2(4.0, 2.0);

/// One entry's block as the grid places it.
#[derive(Debug)]
pub(crate) struct Block<'a> {
    /// Where it goes on the screen.
    pub(crate) rect: Rect,
    /// Its studio's colour.
    pub(crate) fill: Color32,
    /// Whether its type is drawn striped.
    pub(crate) striped: bool,
    /// Its type's name, if it has a known type.
    pub(crate) kind: Option<&'a str>,
    /// Its [`main_text`].
    pub(crate) main: Option<&'a str>,
    /// "10:00–12:00".
    pub(crate) time: String,
    /// Its studio's name.
    pub(crate) studio: &'a str,
    /// Whether its entry is being dragged: the block is its old place.
    pub(crate) faded: bool,
}

/// Draws `block` as a button of its own (`id`), clipped to `ui`'s clip rect: the fill with rounded corners, the
/// stripes, then the type (small), the main text and, if it fits whole, the time (small), each one line, in the colour
/// readable on the fill. A focused block gets the selection stroke around it. It senses drags whether it can be dragged
/// or not: a drag on it is none of the slots or the scroll area under it.
pub(crate) fn show(ui: &egui::Ui, id: Id, block: &Block<'_>) -> egui::Response {
    let response = ui.interact(block.rect, id, Sense::click_and_drag());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            ui.is_enabled(),
            accessible_label(block.main, &block.time, block.studio, block.kind),
        )
    });
    if !ui.is_rect_visible(block.rect) {
        return response;
    }
    let mut painter = ui.painter().clone();
    if block.faded {
        painter.multiply_opacity(FADED_OPACITY);
    }
    paint_fill(&painter, block.rect, block.fill, block.striped);
    let mark = contrast_mark(block.fill);
    let text_painter = painter.with_clip_rect(block.rect.intersect(painter.clip_rect()));
    let text_rect = block.rect.shrink2(TEXT_PADDING);
    let (left, width) = (text_rect.left(), text_rect.width().max(0.0));
    let mut top = text_rect.top();
    let lines = [(block.kind, TextStyle::Small), (block.main, TextStyle::Body)];
    for (text, style) in lines {
        let Some(text) = text else { continue };
        if top >= block.rect.bottom() {
            break;
        }
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, style);
        let height = galley.size().y;
        text_painter.galley(pos2(left, top), galley, mark);
        top += height;
    }
    // One row of small text: laid out only when it fits whole.
    if top + ui.text_style_height(&TextStyle::Small) <= text_rect.bottom() {
        let time = WidgetText::from(block.time.as_str()).into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            width,
            TextStyle::Small,
        );
        text_painter.galley(pos2(left, top), time, mark);
    }
    if response.has_focus() {
        painter.rect_stroke(
            block.rect,
            BLOCK_CORNER,
            ui.visuals().selection.stroke,
            StrokeKind::Outside,
        );
    }
    response
}

/// Fills `rect` with `fill`, its corners rounded, and stripes it when `striped`.
pub(crate) fn paint_fill(painter: &egui::Painter, rect: Rect, fill: Color32, striped: bool) {
    painter.rect_filled(rect, BLOCK_CORNER, fill);
    if striped {
        let clip = stripe_clip(rect, BLOCK_CORNER, STRIPE_WIDTH);
        let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
        let stroke = Stroke::new(STRIPE_WIDTH, stripe_color(fill, contrast_mark(fill)));
        for segment in stripes(clip, STRIPE_SPACING) {
            painter.line_segment(segment, stroke);
        }
    }
}

/// The text that tells an entry with the title `title` and the link `link` from others: the title, else its booking's,
/// else the name of the customer it is for (its own or its booking's, a deleted one's too), else nothing.
pub(crate) fn main_text<'a>(title: &'a str, link: EntryLink, directory: &'a Directory) -> Option<&'a str> {
    let of_booking = || directory.booking_of(link).map(|booking| booking.details.title());
    let of_customer = || directory.customer_of(link).map(|customer| customer.details.name());
    let filled = |text: &&str| !text.is_empty();
    Some(title)
        .filter(filled)
        .or_else(|| of_booking().filter(filled))
        .or_else(of_customer)
}

/// The block's accessible name: `<main text>, 10:00–12:00, <studio>`, and `, <type>` when typed; without a main text,
/// "Termin" / "Entry".
pub(crate) fn accessible_label(main: Option<&str>, time: &str, studio: &str, kind: Option<&str>) -> String {
    let text = main.map_or_else(|| t!("calendar.entry").into_owned(), str::to_owned);
    let label = if let Some(kind) = kind {
        t!(
            "calendar.block_typed",
            text = text,
            time = time,
            studio = studio,
            kind = kind
        )
    } else {
        t!("calendar.block", text = text, time = time, studio = studio)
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
