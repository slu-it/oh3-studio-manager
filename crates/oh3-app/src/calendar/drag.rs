//! Dragging in the day and week grid, without its widgets: what a press that has become a drag holds on to, and the
//! quarter hours it stands for wherever the pointer goes.

use egui::{Event, PointerButton, Pos2};
use oh3_core::{Quarter, floor_quarter};

use super::grid::{Column, LAST_START_MINUTES};

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drag {
    /// From the quarter pressed on the empty space of `column`: the range for a new booking.
    Select { column: Column, pressed: Quarter },
}

/// What a drag stands for at a place of the pointer: from `start` to `end` in column `column`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) column: usize,
    pub(crate) start: Quarter,
    pub(crate) end: Quarter,
}

impl Drag {
    /// What the drag stands for in `columns` with the pointer at `minutes` since midnight (below 0 and above 1440
    /// beyond the day). `None` when its column is no longer among them.
    pub(crate) fn target(&self, columns: &[Column], minutes: f32) -> Option<Target> {
        let Drag::Select { column, pressed } = self;
        let under = floor_quarter(minutes.clamp(0.0, LAST_START_MINUTES));
        Some(Target {
            column: columns.iter().position(|known| known == column)?,
            start: under.min(*pressed),
            end: quarter(under.max(*pressed).index() + 1),
        })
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
