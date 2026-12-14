//! What Save does, how the end follows the start, and which bookings the draft overlaps: the sheet's rules without
//! its widgets.

use jiff::civil::Date;
use oh3_core::{Booking, BookingDraft, BookingId, DraftErrors, NewBooking, Quarter, TimeRange, overlapping};
use rust_i18n::t;

use crate::calendar::{block, format};
use crate::store::StoreCommand;

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// The draft is not valid; Save is disabled.
    Invalid,
    /// Editing, and nothing changed: close without a command.
    Unchanged,
    /// Close and send this command.
    Send(StoreCommand),
}

/// The outcome of saving the draft that checked to `checked`, as an edit of `editing` (`unchanged`: the draft is what
/// the sheet opened with) or as a new booking.
pub(super) fn outcome(
    editing: Option<BookingId>,
    checked: Result<NewBooking, DraftErrors>,
    unchanged: bool,
) -> Outcome {
    let Ok(new) = checked else {
        return Outcome::Invalid;
    };
    match editing {
        None => Outcome::Send(StoreCommand::AddBooking(Box::new(new))),
        Some(_) if unchanged => Outcome::Unchanged,
        Some(id) => Outcome::Send(StoreCommand::UpdateBooking(id, Box::new(new))),
    }
}

/// The end after the start moved from `start` to `moved`: the duration stays, capped at 24:00. An end that was not
/// after the start stays where it is.
pub(super) fn end_after_moving_start(start: Quarter, end: Quarter, moved: Quarter) -> Quarter {
    if end.index() <= start.index() {
        return end;
    }
    let duration = end.index() - start.index();
    Quarter::new(moved.index().saturating_add(duration)).unwrap_or(Quarter::END_OF_DAY)
}

/// The bookings of the draft's studio sharing time with it (`kept`, the stored time, instead of the draft's), leaving
/// out `editing`; none while the draft has no studio or no valid time.
pub(super) fn overlaps<'a>(
    editing: Option<BookingId>,
    draft: &BookingDraft,
    kept: Option<TimeRange>,
    bookings: &'a [Booking],
) -> Vec<&'a Booking> {
    let time = kept.map_or_else(|| draft.time(), Ok);
    let (Some(studio), Ok(time)) = (draft.studio, time) else {
        return Vec::new();
    };
    overlapping(&time, studio, editing, bookings)
}

/// "10:00–12:00 Title" for the warning: the booking's part of `day`; the title, else the customer, else "Booking".
pub(super) fn overlap_line(booking: &Booking, day: Date) -> String {
    let (start, end) = oh3_core::clip_to_day(&booking.time, day).unwrap_or((0, 0));
    let text = block::main_text(&booking.details).map_or_else(|| t!("calendar.booking").into_owned(), str::to_owned);
    format!("{} {text}", format::time_span(start, end))
}
