//! Dragging in the day and week grid, without its widgets: what a press that has become a drag holds on to, and the
//! quarter hours it stands for wherever the pointer goes.

use egui::{CursorIcon, Event, Key, PointerButton, Pos2, Rangef};
use jiff::civil::Date;
use oh3_core::{Booking, BookingDraft, BookingId, Quarter, TimeRange, floor_quarter, snap};

use super::grid::{Column, LAST_START_MINUTES};
use crate::style::RESIZE_HANDLE;

/// The pointer's press on the day and week grid, across frames.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Press {
    /// The drag it has become.
    pub(crate) drag: Option<Drag>,
    /// Whether it can be no drag: a dialog or a popup was open, or the window lost the focus, since it began.
    pub(crate) barred: bool,
}

impl Press {
    /// Takes in the `events` of a frame in which the calendar was `covered` by a dialog or a popup, or not.
    pub(crate) fn note(&mut self, events: &[Event], covered: bool) {
        for event in events {
            match event {
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => self.barred = false,
                // The release may go to another window: then the button only seems to be down when the pointer is back.
                Event::WindowFocused(false) => self.barred = true,
                _ => {}
            }
        }
        self.barred |= covered;
    }
}

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drag {
    /// From the quarter pressed on the empty space of `column`: the range for a new booking.
    Select { column: Column, pressed: Quarter },
    /// A booking to another time or day, its duration kept.
    Move(Held),
    /// A booking's start, its end kept.
    ResizeStart(Held),
    /// A booking's end, its start kept.
    ResizeEnd(Held),
}

/// Where on a block the pointer is: what a drag from there changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The handle at the top: the start.
    Start,
    /// Between the handles: the whole booking.
    Middle,
    /// The handle at the bottom: the end.
    End,
}

/// The part of a block from `block.min` down to `block.max` at `y`.
pub(crate) fn part_at(block: Rangef, y: f32) -> Part {
    let handle = RESIZE_HANDLE.min(block.span() / 4.0);
    if y < block.min + handle {
        Part::Start
    } else if y > block.max - handle {
        Part::End
    } else {
        Part::Middle
    }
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
    /// The drag that a press on `part` of the block of `booking` in `column`, at `pressed` minutes since midnight,
    /// starts; `None` when it cannot be dragged.
    pub(crate) fn of_booking(booking: &Booking, column: Column, part: Part, pressed: f32) -> Option<Drag> {
        let draft = BookingDraft::from_booking(booking);
        let (kind, edge): (fn(Held) -> Drag, _) = match part {
            Part::Middle => (Drag::Move, draft.start),
            Part::Start => (Drag::ResizeStart, draft.start),
            Part::End => (Drag::ResizeEnd, draft.end),
        };
        is_draggable(booking).then_some(kind(Held {
            id: booking.id,
            column,
            start: draft.start,
            end: draft.end,
            grab: pressed - f32::from(edge.minutes()),
        }))
    }

    /// The booking dragged; `None` for a selection.
    pub(crate) fn booking(&self) -> Option<BookingId> {
        match self {
            Drag::Select { .. } => None,
            Drag::Move(held) | Drag::ResizeStart(held) | Drag::ResizeEnd(held) => Some(held.id),
        }
    }

    /// The cursor while dragging; `None`: the usual one.
    pub(crate) fn cursor(&self) -> Option<CursorIcon> {
        match self {
            Drag::Select { .. } => None,
            Drag::Move(_) => Some(CursorIcon::Grabbing),
            Drag::ResizeStart(_) | Drag::ResizeEnd(_) => Some(CursorIcon::ResizeVertical),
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
            Drag::ResizeStart(held) => Some(Target {
                column: index_of(&held.column)?,
                start: snap(minutes - held.grab).min(quarter(held.end.index() - 1)),
                end: held.end,
            }),
            Drag::ResizeEnd(held) => Some(Target {
                column: index_of(&held.column)?,
                start: held.start,
                end: snap(minutes - held.grab).max(quarter(held.start.index() + 1)),
            }),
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
    /// It was given up, or its release will never arrive.
    Cancel,
}

/// How the events of a frame end a drag: the first of them that does decides, so a lifted finger (the release, then
/// `PointerGone`) drops. `None`: it goes on. (The lost window focus bars the press, see [`Press::note`].)
pub(crate) fn end(events: &[Event]) -> Option<End> {
    events.iter().find_map(|event| match event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            ..
        } => Some(End::Drop(*pos)),
        // A press while the button is down: its release was lost. egui ends a drag with the release of any button.
        Event::PointerButton { .. }
        | Event::PointerGone
        | Event::Key {
            key: Key::Escape,
            pressed: true,
            ..
        } => Some(End::Cancel),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
