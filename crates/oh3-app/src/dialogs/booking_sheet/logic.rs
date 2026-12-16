//! What the booking sheet's Save does and which drafts it refuses: its rules without its widgets.

use jiff::civil::Date;
use oh3_core::{BookingErrors, BookingStatus, NewBooking, is_upcoming};
use rust_i18n::t;

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// The draft is not valid or refused; Save is disabled.
    Invalid,
    /// Editing, and nothing changed: close without a command.
    Unchanged,
    /// Save this booking: add it, or replace the one being edited.
    Send(Box<NewBooking>),
}

/// The outcome of saving the draft that checked to `checked`: `refused` (its customer is deleted, see [`refused`]) makes
/// it invalid; `unchanged` is whether the draft is what the sheet opened with, which an edit closes without a command.
pub(super) fn outcome(
    checked: Result<NewBooking, BookingErrors>,
    refused: bool,
    editing: bool,
    unchanged: bool,
) -> Outcome {
    let Ok(new) = checked else {
        return Outcome::Invalid;
    };
    if refused {
        Outcome::Invalid
    } else if editing && unchanged {
        Outcome::Unchanged
    } else {
        Outcome::Send(Box::new(new))
    }
}

/// Whether a booking with a deleted customer (`deleted`) is live: not cancelled, and today's or later. Such a booking
/// would send a deleted customer a visit. A sheet opened on one may keep the customer, as it was already so.
pub(in crate::dialogs) fn live_with_deleted_customer(
    deleted: bool,
    status: BookingStatus,
    day: Date,
    today: Date,
) -> bool {
    deleted && status.occupies() && is_upcoming(day, today)
}

/// Whether a draft is refused: its customer is deleted (`deleted`) and the booking is active and upcoming, which was not
/// already so when the sheet opened (`tolerated`: the sheet opened live with the deleted customer).
pub(super) fn refused(deleted: bool, status: BookingStatus, day: Date, today: Date, tolerated: bool) -> bool {
    live_with_deleted_customer(deleted, status, day, today) && !tolerated
}

/// The hint under the date: the booking's `count` entries move along with its day; none without entries.
pub(super) fn moves_along(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some(t!("booking.moves_one").into_owned()),
        count => Some(t!("booking.moves_many", count = count).into_owned()),
    }
}

#[cfg(test)]
mod tests;
