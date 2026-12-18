//! What is still to come for a customer: it keeps them from being deleted, and a deleted one gets none of it any more
//! (ADR 0014).

use jiff::civil::Date;

use crate::calendar::day_range;
use crate::{Booking, BookingStatus, CustomerId, EntryLink, TimeRange};

/// Whether a booking on `day` is today's or still to come.
pub fn is_upcoming(day: Date, today: Date) -> bool {
    day >= today
}

/// Whether `day` is past: before `today`. The complement of [`is_upcoming`].
pub fn is_overdue(day: Date, today: Date) -> bool {
    day < today
}

/// The customer who has a booking of `customer` on `day` with `status` still to come: `customer`, unless it is cancelled
/// or its day is over.
pub fn booking_upcoming_for(customer: CustomerId, status: BookingStatus, day: Date, today: Date) -> Option<CustomerId> {
    (status.occupies() && is_upcoming(day, today)).then_some(customer)
}

/// The customer who has an entry at `time` with `link` still to come: one on its own counts for its customer if it ends
/// after `today` began, one that is part of a booking as long as `booking`, which is that booking, counts
/// ([`booking_upcoming_for`]); without it, for nobody.
pub fn entry_upcoming_for(
    link: EntryLink,
    time: &TimeRange,
    booking: Option<&Booking>,
    today: Date,
) -> Option<CustomerId> {
    match link {
        EntryLink::Standalone(customer) => customer.filter(|_| time.end() > day_range(today).start()),
        EntryLink::Booking(_) => {
            booking.and_then(|booking| booking_upcoming_for(booking.customer, booking.status, booking.day, today))
        }
    }
}

/// Whether a change is refused because it would give a deleted customer something upcoming: afterwards the booking or
/// entry is still to come for the customer `after`, who is `deleted`, and `before` it was not so for the same one. `None`
/// is an item that is not upcoming for anybody, or a new one. So the past of a deleted customer stays editable, and what
/// was upcoming for them already.
pub fn refused_for_deleted(before: Option<CustomerId>, after: Option<CustomerId>, deleted: bool) -> bool {
    deleted && after.is_some() && after != before
}

#[cfg(test)]
mod tests;
