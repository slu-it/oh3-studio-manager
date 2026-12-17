//! One entry block: its text, its stripes, how a screen reader names it, and painting it as a button of its own.

use std::borrow::Cow;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::epaint::{RoundedRect, tessellator::path::rounded_rectangle};
use egui::{
    Color32, Galley, Id, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, TextWrapMode, WidgetInfo,
    WidgetText, pos2, vec2,
};
use oh3_core::{BookingStatus, EntryLink, StudioColor};
use rust_i18n::t;

use crate::app::directory::Directory;
use crate::booking_status;
use crate::names::shown_name;
use crate::studio_colors::{self, contrast_mark};
use crate::style::{BEHIND_OPACITY, BLOCK_CORNER, FADED_OPACITY, SMALL, STRIPE_SPACING, STRIPE_WIDTH};

/// Space between a block's edges and its text.
pub(crate) const TEXT_PADDING: egui::Vec2 = egui::vec2(4.0, 2.0);

/// One entry's block as the grid places it.
#[derive(Debug)]
pub(crate) struct Block<'a> {
    /// Where it goes on the screen.
    pub(crate) rect: Rect,
    /// Its colours, and whether it is striped.
    pub(crate) look: Look,
    /// Its booking's status, if it is part of one the app knows.
    pub(crate) status: Option<BookingStatus>,
    /// Its type's name, if it has a known type.
    pub(crate) kind: Option<&'a str>,
    /// Its [`main_text`].
    pub(crate) main: Option<Cow<'a, str>>,
    /// "10:00–12:00".
    pub(crate) time: String,
    /// Its studio's name.
    pub(crate) studio: &'a str,
    /// Whether its entry is being dragged: the block is its old place.
    pub(crate) faded: bool,
}

/// Draws `block` as a button of its own (`id`), clipped to `ui`'s clip rect: the fill with rounded corners, the
/// stripes, then the type (small), the main text and, if it fits whole, the time (small), each one line, in the colour
/// readable on the fill, with the icon of its booking's status ([`paint_lines`]). A focused block gets the selection stroke
/// around it. It senses drags whether it can be dragged or not: a drag on it is none of the slots or the scroll area
/// under it.
pub(crate) fn show(ui: &egui::Ui, id: Id, block: &Block<'_>) -> egui::Response {
    let response = ui.interact(block.rect, id, Sense::click_and_drag());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            ui.is_enabled(),
            accessible_label(
                block.main.as_deref(),
                &block.time,
                block.studio,
                block.kind,
                block.status,
            ),
        )
    });
    if !ui.is_rect_visible(block.rect) {
        return response;
    }
    let mut painter = ui.painter().clone();
    if block.faded {
        painter.multiply_opacity(FADED_OPACITY);
    }
    block.look.paint(&painter, block.rect);
    paint_lines(ui, &painter, block);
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

/// The sizes a block's status icon is tried in ([`choose`]): twice the small text, so that it reads at a glance, else, in a
/// block too low or too narrow for that (half an hour at the default zoom, four side by side in the Week), the small
/// text's own.
const BLOCK_ICON_SIZES: [f32; 2] = [2.0 * SMALL, SMALL];

/// The lines of `block` and the icon of its status: at the top right beside the first lines, or in the middle of the top
/// instead of all lines where the first would be nothing but dots.
fn paint_lines(ui: &egui::Ui, painter: &egui::Painter, block: &Block<'_>) {
    let mark = block.look.mark;
    let text_painter = painter.with_clip_rect(block.rect.intersect(painter.clip_rect()));
    let text_rect = block.rect.shrink2(TEXT_PADDING);
    let width = text_rect.width().max(0.0);
    let all: Vec<(&str, TextStyle)> = [(block.kind, TextStyle::Small), (block.main.as_deref(), TextStyle::Body)]
        .into_iter()
        .filter_map(|(text, style)| Some((text?, style)))
        .chain([(block.time.as_str(), TextStyle::Small)])
        .collect();
    let icon = block
        .status
        .and_then(|status| block_icon(ui, status, vec2(width, block.rect.bottom() - text_rect.top()), &all));
    let mut lines = all.into_iter().peekable();
    // The lines that start beside the icon leave it room.
    let mut beside = None;
    match icon {
        Some((icon, Place::Alone)) => {
            let at = pos2(text_rect.center().x - icon.size().x / 2.0, text_rect.top());
            text_painter.galley(at, icon, mark);
            return;
        }
        Some((icon, Place::Beside)) => {
            beside = Some(Beside::new(text_rect.top(), icon.size()));
            let at = pos2(text_rect.right() - icon.size().x, text_rect.top());
            text_painter.galley(at, icon, mark);
        }
        None => {}
    }
    let mut top = text_rect.top();
    while let Some((text, style)) = lines.next() {
        // The time, the last line, is laid out only when it fits whole; the others are cut off at the block's end.
        let whole = top + ui.text_style_height(&style) <= text_rect.bottom();
        let last = lines.peek().is_none();
        if last && !whole || top >= block.rect.bottom() {
            break;
        }
        let room = line_room(width, top, beside);
        let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), room, style);
        let height = galley.size().y;
        text_painter.galley(pos2(text_rect.left(), top), galley, mark);
        top += height;
    }
}

/// The status icon at a block's top right, as far as the lines beside it care.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Beside {
    /// Where the icon ends; a line that starts above it is beside it.
    bottom: f32,
    /// What the icon takes from such a line ([`room_of`]).
    room: f32,
}

impl Beside {
    /// The icon `size` big, at the top `top` of a block's text.
    fn new(top: f32, size: egui::Vec2) -> Beside {
        Beside {
            bottom: top + size.y,
            room: icon_room(size.x),
        }
    }
}

/// The width a line that starts at `top` has in a block's text `width`: less what the icon `beside` takes, if the line
/// starts above the icon's bottom; a line starting there or lower is below it and has the whole width.
fn line_room(width: f32, top: f32, beside: Option<Beside>) -> f32 {
    let taken = beside.filter(|icon| top < icon.bottom).map_or(0.0, |icon| icon.room);
    (width - taken).max(0.0)
}

/// How much of the studio's colour the fill of a requested booking's entry has; the rest is the panel.
const REQUESTED_OPACITY: f32 = 0.45;
/// The same for a cancelled booking's entry, which only the booking's page shows.
const CANCELLED_OPACITY: f32 = 0.6;
/// Width of the outline around an entry of a requested or a cancelled booking.
const OUTLINE: f32 = 1.5;
/// Length of a dash of a cancelled booking's outline, and of the gap after it.
const DASH: f32 = 5.0;
const DASH_GAP: f32 = 4.0;
/// Space between a status icon and the text beside it.
const ICON_GAP: f32 = 4.0;

/// Where the icon of a booking's status goes in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// Beside the text.
    Beside,
    /// In place of the text, of which nothing but the "…" would be left.
    Alone,
}

/// Which of the `icons` (their sizes, largest first) goes where in text `width` wide and `height` high whose lines are
/// `lines` high, from the top; `dots(line, room)` says whether nothing but the "…" is left of that line's text when it is
/// cut to `room`. The first icon that fits the height goes beside the text if every line that starts beside it (above its
/// bottom) keeps more than the "…"; else alone, in place of all text, if it fits the width and the first line would be
/// nothing but the "…" anyway; else the next one is tried. `None`: no icon, for want of room.
fn choose(
    width: f32,
    height: f32,
    icons: &[egui::Vec2],
    lines: &[f32],
    dots: impl Fn(usize, f32) -> bool,
) -> Option<(usize, Place)> {
    icons.iter().enumerate().find_map(|(at, icon)| {
        if icon.y > height {
            return None;
        }
        let mut tops = lines.iter().scan(0.0, |top, height| {
            let this = *top;
            *top += height;
            Some(this)
        });
        let beside = tops.by_ref().take_while(|top| *top < icon.y).count().max(1);
        if (0..beside).all(|line| !dots(line, width - icon_room(icon.x))) {
            Some((at, Place::Beside))
        } else if icon.x <= width && dots(0, width) {
            Some((at, Place::Alone))
        } else {
            None
        }
    })
}

/// The icon of the booking's `status` in a block's text of `size` with the lines `lines` (text and style, from the top), in
/// the largest of [`BLOCK_ICON_SIZES`] that fits, and where it goes ([`choose`]); `None` where none has room.
fn block_icon(
    ui: &egui::Ui,
    status: BookingStatus,
    size: egui::Vec2,
    lines: &[(&str, TextStyle)],
) -> Option<(Arc<Galley>, Place)> {
    let icons = BLOCK_ICON_SIZES.map(|font| icon_galley(ui, status, font));
    let heights: Vec<f32> = lines.iter().map(|(_, style)| ui.text_style_height(style)).collect();
    let dots = |line: usize, room: f32| {
        lines
            .get(line)
            .is_some_and(|(text, style)| cut_to_dots(ui, text, style, room))
    };
    let sizes = icons.each_ref().map(|icon| icon.size());
    let (at, place) = choose(size.x, size.y, &sizes, &heights, dots)?;
    icons.into_iter().nth(at).map(|icon| (icon, place))
}

/// The icon of the booking's `status` at the small text's size, for the one line of a chip, `room` wide, that also shows
/// `text` in `style`, and where it goes ([`choose`]); `None` without a status, and when the line has no room for it.
pub(crate) fn status_icon(
    ui: &egui::Ui,
    status: Option<BookingStatus>,
    room: f32,
    text: &str,
    style: &TextStyle,
) -> Option<(Arc<Galley>, Place)> {
    let icon = icon_galley(ui, status?, SMALL);
    let height = ui.text_style_height(style);
    let (_, place) = choose(room, f32::INFINITY, &[icon.size()], &[height], |_, room| {
        cut_to_dots(ui, text, style, room)
    })?;
    Some((icon, place))
}

/// The glyph of `status` at the font size `size`.
fn icon_galley(ui: &egui::Ui, status: BookingStatus, size: f32) -> Arc<Galley> {
    WidgetText::from(RichText::new(booking_status::glyph(status)).size(size)).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Small,
    )
}

/// Whether nothing but the "…" is left of `text` in `style` cut to `room`, as the line will be cut: egui leaves the "…" alone
/// also where the first character beside it would just fit.
fn cut_to_dots(ui: &egui::Ui, text: &str, style: &TextStyle, room: f32) -> bool {
    only_dots(&WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), room.max(0.0), style.clone()))
}

/// Whether `galley` shows nothing of its text but the "…" that says it was cut.
fn only_dots(galley: &Galley) -> bool {
    galley.elided && galley.rows.first().is_none_or(|row| row.text() == "…")
}

/// How much of its line `icon` takes from the text beside it.
pub(crate) fn room_of(icon: &Galley) -> f32 {
    icon_room(icon.size().x)
}

/// How much of its line an icon `width` wide takes: its width and the gap after it.
fn icon_room(width: f32) -> f32 {
    width + ICON_GAP
}

/// The colours an entry's block, chip and preview are drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    fill: Color32,
    /// The colour of its text and its icon: readable on the fill and on the stripes.
    pub(crate) mark: Color32,
    outline: Option<Outline>,
    /// The colour of its stripes, if it has any.
    stripe: Option<Color32>,
}

/// The outline inside an entry's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Outline {
    color: Color32,
    dashed: bool,
}

impl Look {
    /// The look of an entry in a studio of `color`, of a `striped` type or not, whose booking has `status`: in the
    /// studio's colour, or, as long as the booking is only requested, paler with an outline in that colour, or with a
    /// dashed one once the booking is cancelled.
    pub(crate) fn new(
        color: StudioColor,
        striped: bool,
        status: Option<BookingStatus>,
        visuals: &egui::Visuals,
    ) -> Look {
        let full = studio_colors::fill(color, visuals.dark_mode);
        let (opacity, dashed) = match status {
            Some(BookingStatus::Requested) => (REQUESTED_OPACITY, false),
            Some(BookingStatus::Cancelled) => (CANCELLED_OPACITY, true),
            Some(BookingStatus::Confirmed | BookingStatus::Paid | BookingStatus::Done) | None => {
                let mark = contrast_mark(full);
                return Look {
                    fill: full,
                    mark,
                    outline: None,
                    stripe: striped.then(|| stripe_color(full, mark)),
                };
            }
        };
        // Opaque, so it looks the same over the shaded hours.
        let paler = visuals.panel_fill.lerp_to_gamma(full, opacity);
        let mark = if dashed {
            contrast_mark(paler)
        } else {
            // The theme's strongest text: its normal one has too little contrast on most of the fills.
            visuals.strong_text_color()
        };
        Look {
            fill: paler,
            mark,
            outline: Some(Outline { color: full, dashed }),
            stripe: striped.then(|| stripe_color(paler, mark)),
        }
    }

    /// This look for an entry that is none of the booking whose page it is on: every part of it mixed with the panel to
    /// [`BEHIND_OPACITY`], fainter than a dragged block's old place, but opaque, so no hour line runs through it. Its text
    /// is greyed too ([`greyed_mark`]), so that it does not read as one of the booking's own.
    pub(crate) fn behind(self, visuals: &egui::Visuals) -> Look {
        let mix = |color| visuals.panel_fill.lerp_to_gamma(color, BEHIND_OPACITY);
        let fill = mix(self.fill);
        let stripe = self.stripe.map(mix);
        Look {
            fill,
            mark: greyed_mark(contrast_mark(fill), fill, stripe),
            outline: self.outline.map(|outline| Outline {
                color: mix(outline.color),
                ..outline
            }),
            stripe,
        }
    }

    /// Fills `rect`, its corners rounded, with the stripes of a striped type, and outlines it inside its edge.
    pub(crate) fn paint(&self, painter: &egui::Painter, rect: Rect) {
        painter.rect_filled(rect, BLOCK_CORNER, self.fill);
        if let Some(stripe) = self.stripe {
            let clip = stripe_clip(rect, BLOCK_CORNER, STRIPE_WIDTH);
            let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
            let stroke = Stroke::new(STRIPE_WIDTH, stripe);
            for segment in stripes(clip, STRIPE_SPACING) {
                painter.line_segment(segment, stroke);
            }
        }
        if let Some(outline) = self.outline {
            let stroke = Stroke::new(OUTLINE, outline.color);
            if outline.dashed {
                painter.extend(Shape::dashed_line(&dash_path(rect), stroke, DASH, DASH_GAP));
            } else {
                painter.rect_stroke(rect, BLOCK_CORNER, stroke, StrokeKind::Inside);
            }
        }
    }
}

/// The way a dashed outline takes around a block `rect`, along its rounded corners and back to its start, in the middle of
/// the outline's width.
fn dash_path(rect: Rect) -> Vec<Pos2> {
    let mut path = Vec::new();
    let middle = RoundedRect::new(rect.shrink(OUTLINE / 2.0), BLOCK_CORNER - OUTLINE / 2.0);
    rounded_rectangle(&mut path, middle);
    path.extend(path.first().copied());
    path
}

/// How far `mark` moves toward `fill` at most: the text is greyed, but stays readable.
const GREYED_CONTRAST: f32 = 3.0;

/// `mark` moved toward `fill` as far as it keeps [`GREYED_CONTRAST`] on the fill and on the `stripe`, if there is one:
/// the same faint text on every colour. Found by halving the step from the plain mark, which keeps it, toward the fill,
/// which does not; what it returns keeps it in any case (a test checks every colour in both themes).
fn greyed_mark(mark: Color32, fill: Color32, stripe: Option<Color32>) -> Color32 {
    let keeps = |color: Color32| {
        std::iter::once(fill)
            .chain(stripe)
            .all(|under| studio_colors::contrast_ratio(color, under) >= GREYED_CONTRAST)
    };
    let (mut readable, mut too_faint) = (0.0_f32, 1.0_f32);
    for _ in 0..12 {
        let middle = f32::midpoint(readable, too_faint);
        if keeps(mark.lerp_to_gamma(fill, middle)) {
            readable = middle;
        } else {
            too_faint = middle;
        }
    }
    mark.lerp_to_gamma(fill, readable)
}

/// The text that tells an entry with the title `title` and the link `link` from others: the title, else its booking's,
/// else the name of the customer it is for (its own or its booking's), marked at its end if they were deleted
/// ([`shown_name`]), else nothing.
pub(crate) fn main_text<'a>(title: &'a str, link: EntryLink, directory: &'a Directory) -> Option<Cow<'a, str>> {
    let of_booking = || directory.booking_of(link).map(|booking| booking.details.title());
    let of_customer = || directory.customer_of(link).map(shown_name);
    let filled = |text: &&str| !text.is_empty();
    Some(title)
        .filter(filled)
        .or_else(|| of_booking().filter(filled))
        .map(Cow::Borrowed)
        .or_else(|| of_customer().map(Cow::Owned))
}

/// The block's accessible name: `<main text>, 10:00–12:00, <studio>`, then `, <type>` when typed and `, booking confirmed`
/// when part of a booking with a known `status`; without a main text, "Termin" / "Entry".
pub(crate) fn accessible_label(
    main: Option<&str>,
    time: &str,
    studio: &str,
    kind: Option<&str>,
    status: Option<BookingStatus>,
) -> String {
    let text = main.map_or_else(|| t!("calendar.entry").into_owned(), str::to_owned);
    let mut label = if let Some(kind) = kind {
        t!(
            "calendar.block_typed",
            text = text,
            time = time,
            studio = studio,
            kind = kind
        )
    } else {
        t!("calendar.block", text = text, time = time, studio = studio)
    }
    .into_owned();
    if let Some(status) = status {
        label.push_str(", ");
        label.push_str(&booking_status::of_booking(status));
    }
    label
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
