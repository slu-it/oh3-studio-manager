//! What the booking sheet's Save does and how many entries move along: its rules without its widgets.

use oh3_core::{BookingErrors, CustomerId, NewBooking};
use rust_i18n::t;

use crate::app::directory::Directory;
use crate::widgets::customer_picker::CustomerPicker;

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

/// The outcome of saving the draft that checked to `checked`: `refused` (it is an upcoming booking of a deleted customer)
/// makes it invalid; `unchanged` is whether the draft is what the sheet opened with, which an edit closes without a command.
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

/// The hint under the date: the booking's `count` entries move along with its day; none without entries.
pub(super) fn moves_along(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some(t!("booking.moves_one").into_owned()),
        count => Some(t!("booking.moves_many", count = count).into_owned()),
    }
}

/// The placeholder of the title: the name the booking shows without one, which is the shown name of the customer picked
/// in `picker`. Nothing without a customer or for one the app does not know.
pub(super) fn title_hint(
    customer: Option<CustomerId>,
    picker: &CustomerPicker,
    directory: &Directory,
) -> Option<String> {
    picker.known_name(customer?, directory)
}

#[cfg(test)]
mod tests;
