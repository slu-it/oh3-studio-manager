//! The notes below a block's time: its entry's, its booking's and its customer's.

use egui::{Color32, Painter, Rect, TextStyle, TextWrapMode, WidgetText, pos2};
use oh3_core::EntryLink;
use oh3_ui::directory::Directory;

use super::{Beside, line_room};

/// Space above each note.
pub(crate) const NOTE_GAP: f32 = 3.0;

/// The non-empty notes of an entry with the note `entry_note` and the link `link`, in the order entry, booking (the one
/// the app knows), customer (the one the entry is for, its own or its booking's, a deleted one too). Notes are stored
/// cleaned, so an empty one is exactly `is_empty`.
pub(crate) fn notes<'a>(entry_note: &'a str, link: EntryLink, directory: &'a Directory) -> Vec<&'a str> {
    let of_booking = directory.booking_of(link).map(|booking| booking.details.note());
    let of_customer = directory.customer_of(link).map(|customer| customer.details.notes());
    [Some(entry_note), of_booking, of_customer]
        .into_iter()
        .flatten()
        .filter(|note| !note.is_empty())
        .collect()
}

/// How many of the notes of the `heights` fit between `top` and `bottom`: each one starts [`NOTE_GAP`] below the
/// previous one's end and is counted only if it ends at or above `bottom`; the first that does not fit ends the count.
pub(super) fn fitting(top: f32, bottom: f32, heights: &[f32]) -> usize {
    let mut top = top;
    let mut count = 0;
    for height in heights {
        top += NOTE_GAP;
        if top + height > bottom {
            break;
        }
        top += height;
        count += 1;
    }
    count
}

/// Where a block's notes are painted.
pub(super) struct Area {
    /// The block's text rect: the notes start at its left edge and must end above its bottom.
    pub(super) text: Rect,
    /// The width of the text.
    pub(super) width: f32,
    /// Where the first note starts, before its gap: the end of the time.
    pub(super) top: f32,
    /// The status icon beside the first lines.
    pub(super) beside: Option<Beside>,
}

/// Paints the `notes` that fit whole below `area.top`, small and wrapped to the room their line has, in `mark`.
pub(super) fn paint(ui: &egui::Ui, painter: &Painter, notes: &[&str], area: &Area, mark: Color32) {
    let mut top = area.top;
    let mut galleys = Vec::with_capacity(notes.len());
    for note in notes {
        top += NOTE_GAP;
        let room = line_room(area.width, top, area.beside);
        let galley = WidgetText::from(*note).into_galley(ui, Some(TextWrapMode::Wrap), room, TextStyle::Small);
        top += galley.size().y;
        galleys.push((galley, top));
    }
    let heights: Vec<f32> = galleys.iter().map(|(galley, _)| galley.size().y).collect();
    let fit = fitting(area.top, area.text.bottom(), &heights);
    for (galley, end) in galleys.into_iter().take(fit) {
        let at = pos2(area.text.left(), end - galley.size().y);
        painter.galley(at, galley, mark);
    }
}

#[cfg(test)]
mod tests;
