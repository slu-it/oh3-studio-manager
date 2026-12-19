//! Dragging in the day and week grid, without its widgets: what a press that has become a drag holds on to, and the
//! quarter hours it stands for wherever the pointer goes.

use egui::{CursorIcon, Event, InputState, Key, PointerButton, Pos2, Rangef, TouchPhase};
use jiff::civil::Date;
use oh3_core::{CalendarEntry, EntryDraft, EntryId, EntryLink, Quarter, TimeRange, floor_quarter, snap};

use super::grid::{Column, LAST_START_MINUTES};
use oh3_ui::style::RESIZE_HANDLE;

/// How long a finger rests before it drags instead of scrolling, in seconds.
pub(crate) const TOUCH_HOLD: f64 = 0.4;

/// The pointer's press on the day and week grid, across frames.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Press {
    /// Where it began, in the frame it did: the grid looks up what lies there.
    pub(crate) origin: Option<Pos2>,
    /// What it is on; `None` once it is a gesture, or can be neither a click nor a drag any more.
    pub(crate) on: Option<Pressed>,
    /// When the finger went down, in egui's input time; `None`: a mouse or trackpad.
    pub(crate) finger: Option<f64>,
    /// What it has become; `None`: it may still be a click.
    pub(crate) gesture: Option<Gesture>,
    /// Whether it can be no drag: a dialog or a popup was open, or the window lost the focus, since it began.
    pub(crate) barred: bool,
}

/// What lay under the pointer when it was pressed. Decided in that frame and kept: until the pointer has moved far
/// enough for a drag, the content may scroll and the entries may change, and egui gives the press to whatever is under
/// the pointer at the end of a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pressed {
    /// A quarter of a column's empty space.
    Slot(Column, Quarter),
    /// An entry's block.
    Entry {
        id: EntryId,
        time: TimeRange,
        /// The drag it starts; `None` when the entry cannot be dragged.
        drag: Option<Drag>,
    },
}

impl Pressed {
    /// The drag it starts with the `entries` there are now: none when its entry is gone or has another time. An entry that
    /// is part of a booking by now is moved within its column only: it stays on the booking's day (ADR 0014).
    pub(crate) fn drag(self, entries: &[CalendarEntry]) -> Option<Drag> {
        match self {
            Pressed::Slot(column, pressed) => Some(Drag::Select { column, pressed }),
            Pressed::Entry { id, time, drag } => {
                let entry = entries.iter().find(|entry| entry.id == id && entry.time == time)?;
                Some(match (drag?, entry.link) {
                    (Drag::Move(held), EntryLink::Booking(_)) => Drag::MoveInColumn(held),
                    (drag, _) => drag,
                })
            }
        }
    }
}

/// What a press that moves on the grid becomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Gesture {
    Drag(Drag),
    /// A finger scrolls the grid.
    Swipe,
}

/// What a press becomes when it has moved too far for a click: the `drag` it would start (`None` when nothing can be
/// dragged there), but a finger down for only `touch_held` seconds swipes (`None`: a mouse or trackpad).
pub(crate) fn gesture(touch_held: Option<f64>, drag: Option<Drag>) -> Option<Gesture> {
    let rested = touch_held.is_none_or(|held| held >= TOUCH_HOLD);
    match drag.filter(|_| rested) {
        Some(drag) => Some(Gesture::Drag(drag)),
        None => touch_held.map(|_| Gesture::Swipe),
    }
}

impl Press {
    /// The drag in progress.
    pub(crate) fn drag(&self) -> Option<Drag> {
        match self.gesture {
            Some(Gesture::Drag(drag)) => Some(drag),
            Some(Gesture::Swipe) | None => None,
        }
    }

    /// Takes in the `input` of a frame in which the calendar was `covered` by a dialog or a popup, or not.
    pub(crate) fn note(&mut self, input: &InputState, covered: bool) {
        self.origin = None;
        for event in &input.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    // During a gesture its release was lost: the press only ends it.
                    self.origin = self.gesture.is_none().then_some(*pos);
                    self.on = None;
                    self.finger = input.any_touches().then_some(input.time);
                    self.barred = false;
                }
                // The release may go to another window: then the button only seems to be down when the pointer is back.
                Event::WindowFocused(false) => self.barred = true,
                _ => {}
            }
        }
        self.barred |= covered;
    }

    /// Forgets what the press is on when the frame's `events` after it ended it, so it can become nothing any more.
    pub(crate) fn settle(&mut self, events: &[Event]) {
        let pressed = events.iter().rposition(is_press).map_or(0, |index| index + 1);
        if end(&events[pressed..]).is_some() {
            self.on = None;
        }
    }

    /// Drops the gesture and what the press is on: the rest of the press does nothing.
    pub(crate) fn let_go(&mut self) {
        (self.origin, self.on, self.gesture) = (None, None, None);
    }
}

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drag {
    /// From the quarter pressed on the empty space of `column`: the range for a new entry.
    Select { column: Column, pressed: Quarter },
    /// An entry to another time or day, its duration kept.
    Move(Held),
    /// An entry to another time in its column, its duration kept.
    MoveInColumn(Held),
    /// An entry's start, its end kept.
    ResizeStart(Held),
    /// An entry's end, its start kept.
    ResizeEnd(Held),
}

/// Where on a block the pointer is: what a drag from there changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The handle at the top: the start.
    Start,
    /// Between the handles: the whole entry.
    Middle,
    /// The handle at the bottom: the end.
    End,
}

/// The part of a block from `block.min` down to `block.max` at `y`; `None` above and below it.
pub(crate) fn part_at(block: Rangef, y: f32) -> Option<Part> {
    if !block.contains(y) {
        return None;
    }
    let handle = RESIZE_HANDLE.min(block.span() / 4.0);
    Some(if y < block.min + handle {
        Part::Start
    } else if y > block.max - handle {
        Part::End
    } else {
        Part::Middle
    })
}

/// The entry a drag holds, as it was when pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    pub(crate) id: EntryId,
    /// The column its block is in.
    pub(crate) column: Column,
    pub(crate) start: Quarter,
    pub(crate) end: Quarter,
    /// How many minutes the pointer was below the dragged edge (the start when moving) when pressed: it stays so.
    pub(crate) grab: f32,
}

/// Whether `entry` can be dragged: only a time the entry sheet can show exactly can be given another start or end
/// in quarter hours, so not one off the 15-minute grid or across midnight (ADR 0013).
pub(crate) fn is_draggable(entry: &CalendarEntry) -> bool {
    exact_time(entry, &EntryDraft::from_entry(entry)) == Some(entry.time)
}

/// The time of `draft`, a draft of `entry`, if the sheet shows exactly that day, start and end for it: not when one
/// of them lies in the spring-forward gap, which the clock skips.
fn exact_time(entry: &CalendarEntry, draft: &EntryDraft) -> Option<TimeRange> {
    let time = draft.time().ok()?;
    let stored = CalendarEntry { time, ..entry.clone() };
    (EntryDraft::from_entry(&stored) == *draft).then_some(time)
}

/// The time `entry` gets from `start` to `end` on `date`; `None` when that is the time it has, or when that day has
/// no such time ([`exact_time`]).
pub(crate) fn new_time(entry: &CalendarEntry, date: Date, start: Quarter, end: Quarter) -> Option<TimeRange> {
    let draft = EntryDraft {
        date,
        start,
        end,
        ..EntryDraft::from_entry(entry)
    };
    exact_time(entry, &draft).filter(|time| *time != entry.time)
}

/// What a drag stands for at a place of the pointer: from `start` to `end` in column `column`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) column: usize,
    pub(crate) start: Quarter,
    pub(crate) end: Quarter,
}

impl Drag {
    /// The drag that a press on `part` of the block of `entry` in `column`, at `pressed` minutes since midnight,
    /// starts; `None` when it cannot be dragged.
    pub(crate) fn of_entry(entry: &CalendarEntry, column: Column, part: Part, pressed: f32) -> Option<Drag> {
        let draft = EntryDraft::from_entry(entry);
        let (kind, edge): (fn(Held) -> Drag, _) = match part {
            Part::Middle => (Drag::Move, draft.start),
            Part::Start => (Drag::ResizeStart, draft.start),
            Part::End => (Drag::ResizeEnd, draft.end),
        };
        is_draggable(entry).then_some(kind(Held {
            id: entry.id,
            column,
            start: draft.start,
            end: draft.end,
            grab: pressed - f32::from(edge.minutes()),
        }))
    }

    /// The entry dragged; `None` for a selection.
    pub(crate) fn entry(&self) -> Option<EntryId> {
        match self {
            Drag::Select { .. } => None,
            Drag::Move(held) | Drag::MoveInColumn(held) | Drag::ResizeStart(held) | Drag::ResizeEnd(held) => {
                Some(held.id)
            }
        }
    }

    /// The cursor while dragging; `None`: the usual one.
    pub(crate) fn cursor(&self) -> Option<CursorIcon> {
        match self {
            Drag::Select { .. } => None,
            Drag::Move(_) | Drag::MoveInColumn(_) => Some(CursorIcon::Grabbing),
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
            Drag::Move(held) | Drag::MoveInColumn(held) => {
                let own = index_of(&held.column)?;
                // Another day, but never another studio: in the combined Day every column is another studio's.
                let same_studio = columns.get(under)?.studio == held.column.studio;
                let moves = same_studio && matches!(self, Drag::Move(_));
                let duration = held.end.index() - held.start.index();
                let start = snap(minutes - held.grab)
                    .index()
                    .min(Quarter::END_OF_DAY.index() - duration);
                Some(Target {
                    column: if moves { under } else { own },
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

/// Whether `event` presses the primary button.
fn is_press(event: &Event) -> bool {
    matches!(
        event,
        Event::PointerButton {
            button: PointerButton::Primary,
            pressed: true,
            ..
        }
    )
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
        // A finger put down during a gesture is a second one: a pinch.
        Event::PointerButton { .. }
        | Event::PointerGone
        | Event::Touch {
            phase: TouchPhase::Start,
            ..
        }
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
