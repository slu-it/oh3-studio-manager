//! Dragging in the day and week grid, without its widgets: what a press that has become a drag holds on to, and the
//! quarter hours it stands for wherever the pointer goes.

use egui::{Event, PointerButton, Pos2};
use jiff::civil::Date;
use oh3_core::{Booking, BookingDraft, BookingId, Quarter, TimeRange, floor_quarter, snap};

use super::grid::{Column, LAST_START_MINUTES};

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drag {
    /// From the quarter pressed on the empty space of `column`: the range for a new booking.
    Select { column: Column, pressed: Quarter },
    /// A booking to another time or day, its duration kept.
    Move(Held),
}

/// The booking a drag holds, as it was when pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    pub(crate) id: BookingId,
    /// The column its block is in.
    pub(crate) column: Column,
    pub(crate) start: Quarter,
    pub(crate) end: Quarter,
    /// How many minutes the pointer was below the dragged edge (the start when moving) when pressed: it stays so.
    pub(crate) grab: f32,
}

/// Whether `booking` can be dragged: only a time the booking sheet can show exactly can be given another start or end
/// in quarter hours, so not one off the 15-minute grid or across midnight (ADR 0013).
pub(crate) fn is_draggable(booking: &Booking) -> bool {
    exact_time(booking, &BookingDraft::from_booking(booking)) == Some(booking.time)
}

/// The time of `draft`, a draft of `booking`, if the sheet shows exactly that day, start and end for it: not when one
/// of them lies in the spring-forward gap, which the clock skips.
fn exact_time(booking: &Booking, draft: &BookingDraft) -> Option<TimeRange> {
    let time = draft.time().ok()?;
    let stored = Booking {
        time,
        ..booking.clone()
    };
    (BookingDraft::from_booking(&stored) == *draft).then_some(time)
}

/// The time `booking` gets from `start` to `end` on `date`; `None` when that is the time it has, or when that day has
/// no such time ([`exact_time`]).
pub(crate) fn new_time(booking: &Booking, date: Date, start: Quarter, end: Quarter) -> Option<TimeRange> {
    let draft = BookingDraft {
        date,
        start,
        end,
        ..BookingDraft::from_booking(booking)
    };
    exact_time(booking, &draft).filter(|time| *time != booking.time)
}

/// What a drag stands for at a place of the pointer: from `start` to `end` in column `column`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) column: usize,
    pub(crate) start: Quarter,
    pub(crate) end: Quarter,
}

impl Drag {
    /// The drag that a press on the block of `booking` in `column`, at `pressed` minutes since midnight, starts; `None`
    /// when it cannot be dragged.
    pub(crate) fn of_booking(booking: &Booking, column: Column, pressed: f32) -> Option<Drag> {
        let draft = BookingDraft::from_booking(booking);
        is_draggable(booking).then_some(Drag::Move(Held {
            id: booking.id,
            column,
            start: draft.start,
            end: draft.end,
            grab: pressed - f32::from(draft.start.minutes()),
        }))
    }

    /// The booking dragged; `None` for a selection.
    pub(crate) fn booking(&self) -> Option<BookingId> {
        match self {
            Drag::Select { .. } => None,
            Drag::Move(held) => Some(held.id),
        }
    }

    /// What the drag stands for in `columns` with the pointer over (or nearest to) column `under` at `minutes` since
    /// midnight (below 0 and above 1440 beyond the day). `None` when its column is no longer among them.
    pub(crate) fn target(&self, columns: &[Column], under: usize, minutes: f32) -> Option<Target> {
        let index_of = |column: &Column| columns.iter().position(|known| known == column);
        match self {
            Drag::Select { column, pressed } => {
                let under = floor_quarter(minutes.clamp(0.0, LAST_START_MINUTES));
                Some(Target {
                    column: index_of(column)?,
                    start: under.min(*pressed),
                    end: quarter(under.max(*pressed).index() + 1),
                })
            }
            Drag::Move(held) => {
                let own = index_of(&held.column)?;
                // Another day, but never another studio: in the combined Day every column is another studio's.
                let same_studio = columns.get(under)?.studio == held.column.studio;
                let duration = held.end.index() - held.start.index();
                let start = snap(minutes - held.grab)
                    .index()
                    .min(Quarter::END_OF_DAY.index() - duration);
                Some(Target {
                    column: if same_studio { under } else { own },
                    start: quarter(start),
                    end: quarter(start + duration),
                })
            }
        }
    }
}

/// Quarter `index`, at most 24:00.
fn quarter(index: u8) -> Quarter {
    Quarter::new(index).unwrap_or(Quarter::END_OF_DAY)
}

/// How a drag ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum End {
    /// The button was released here.
    Drop(Pos2),
}

/// How the events of a frame end a drag; `None`: it goes on.
pub(crate) fn end(events: &[Event]) -> Option<End> {
    events.iter().find_map(|event| match event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            ..
        } => Some(End::Drop(*pos)),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
