//! Bookings: a studio taken for a time on one day, with a type and the customer's details (ADR 0013).

mod details;
mod draft;

use uuid::Uuid;

use crate::studio::parse_name;
use crate::{NameError, StudioId, TimeRange};

pub use details::{BookingDetails, DetailErrors, FieldError, RawDetails};
pub use draft::{BookingDraft, DraftErrors, NewBooking, StudioError, TimeError};

/// The most characters a booking type name may have, counted as Unicode scalar values after trimming.
pub const MAX_TYPE_NAME_CHARS: usize = 50;

/// Identifies a booking: a UUID version 7 made by the app (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BookingId(pub Uuid);

impl BookingId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> BookingId {
        BookingId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for BookingId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// Identifies a booking type: a UUID version 7 made by the app (ADR 0011); the seed types have fixed ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BookingTypeId(pub Uuid);

impl BookingTypeId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> BookingTypeId {
        BookingTypeId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for BookingTypeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// The booking types a new database starts with, in this order. Their ids are fixed UUID version 7s: the timestamp of
/// 2026-12-13 00:00:00 UTC and a counter 1 to 5 in the random part. The first migration that creates the types inserts
/// exactly these.
pub const SEED_BOOKING_TYPES: [(BookingTypeId, &str); 5] = [
    (
        BookingTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0001)),
        "Fotoshooting",
    ),
    (
        BookingTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0002)),
        "Mietstudio",
    ),
    (
        BookingTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0003)),
        "All-You-Can-Shoot",
    ),
    (
        BookingTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0004)),
        "Blockiert",
    ),
    (
        BookingTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0005)),
        "Event",
    ),
];

/// A stored booking type: its name, and whether its bookings are drawn striped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingType {
    pub id: BookingTypeId,
    pub name: TypeName,
    pub striped: bool,
}

/// A valid booking type name: one line, trimmed, 1 to [`MAX_TYPE_NAME_CHARS`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeName(String);

impl TypeName {
    /// Replaces every control character with a space, trims, and checks the result is a valid type name.
    ///
    /// # Errors
    /// [`NameError::Empty`] for an input of only whitespace and control characters, [`NameError::TooLong`] for more
    /// than [`MAX_TYPE_NAME_CHARS`] characters after trimming.
    pub fn parse(input: &str) -> Result<TypeName, NameError> {
        parse_name(input, MAX_TYPE_NAME_CHARS).map(TypeName)
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the two names are the same ignoring case, Unicode-aware: "ÄRGER" is "ärger". This is
    /// `str::to_lowercase`, not full case folding, so "Straße" and "STRASSE" differ.
    pub fn same_as(&self, other: &TypeName) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }
}

/// A stored booking: one studio, one span of time, an optional type, and the details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    pub id: BookingId,
    pub studio: StudioId,
    pub kind: Option<BookingTypeId>,
    pub time: TimeRange,
    pub details: BookingDetails,
}

/// The bookings of `studio` that share time with `time`, earliest start first, leaving out `except` (the booking being
/// edited). Bookings that only touch (one ends where the other starts) do not overlap.
pub fn overlapping<'a>(
    time: &TimeRange,
    studio: StudioId,
    except: Option<BookingId>,
    bookings: &'a [Booking],
) -> Vec<&'a Booking> {
    let mut found: Vec<&Booking> = bookings
        .iter()
        .filter(|booking| booking.studio == studio && Some(booking.id) != except && booking.time.overlaps(time))
        .collect();
    found.sort_by_key(|booking| booking.time.start());
    found
}

#[cfg(test)]
mod tests;
