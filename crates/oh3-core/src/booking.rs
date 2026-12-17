//! Bookings: what one customer booked for one day, with a status and any number of calendar entries. Never deleted,
//! only archived (ADR 0014).

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::AmbiguousOffset;
use uuid::Uuid;

use crate::calendar::berlin;
use crate::text::{MAX_NOTE_CHARS, MAX_TITLE_CHARS, note_text, people_count, single_line, too_long};
use crate::{CustomerId, EntryId, FieldError, StudioId, TimeRange};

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

/// How far a booking is. The user sets it by hand, in any order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BookingStatus {
    Requested,
    #[default]
    Confirmed,
    /// The shoot is over and its photos are being edited.
    Editing,
    Done,
    Cancelled,
}

impl BookingStatus {
    /// Every status, in the order a booking usually goes through them.
    pub const ALL: [BookingStatus; 5] = [
        BookingStatus::Requested,
        BookingStatus::Confirmed,
        BookingStatus::Editing,
        BookingStatus::Done,
        BookingStatus::Cancelled,
    ];

    /// The lowercase English key the database stores. It must never change for a released status. Migration 6
    /// removed the key `paid` (ADR 0016): whether a booking is paid is a flag of its own.
    pub fn key(self) -> &'static str {
        match self {
            BookingStatus::Requested => "requested",
            BookingStatus::Confirmed => "confirmed",
            BookingStatus::Editing => "editing",
            BookingStatus::Done => "done",
            BookingStatus::Cancelled => "cancelled",
        }
    }

    /// The status with this exact key (case-sensitive); the inverse of [`BookingStatus::key`].
    pub fn from_key(key: &str) -> Option<BookingStatus> {
        BookingStatus::ALL.into_iter().find(|status| status.key() == key)
    }

    /// Whether the booking's entries take up their studios' time: all but a cancelled booking's do.
    pub fn occupies(self) -> bool {
        self != BookingStatus::Cancelled
    }
}

/// A booking's texts as a form holds them: as typed, not yet checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawBooking {
    pub title: String,
    pub note: String,
    pub people: String,
}

/// A booking's checked texts, made only by [`BookingInfo::parse`]; all may be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookingInfo {
    title: String,
    note: String,
    people: Option<u16>,
}

/// Everything wrong with a booking, so a form can show it all at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookingErrors {
    /// No customer is picked.
    pub customer: bool,
    pub title: Option<FieldError>,
    pub note: Option<FieldError>,
    pub people: Option<FieldError>,
}

impl BookingInfo {
    /// Cleans and checks a form's text. The title becomes one line: each control character (NUL, tab, newline, …) a
    /// space, then trimmed. The note keeps its lines: CR LF and CR become LF, other control characters a space, and the
    /// whole note is trimmed. Lengths count Unicode scalar values after cleaning.
    ///
    /// # Errors
    /// [`BookingErrors`] with an error for every field that is not valid: title over 100 characters, note over 2000,
    /// people not a number of ASCII digits from 1 to 999. Empty fields are valid. Its `customer` is always false.
    pub fn parse(raw: &RawBooking) -> Result<BookingInfo, BookingErrors> {
        let title = single_line(&raw.title);
        let note = note_text(&raw.note);
        let title_error = too_long(&title, MAX_TITLE_CHARS);
        let note_error = too_long(&note, MAX_NOTE_CHARS);
        match (title_error, note_error, people_count(raw.people.trim())) {
            (None, None, Ok(people)) => Ok(BookingInfo { title, note, people }),
            (title, note, people) => Err(BookingErrors {
                customer: false,
                title,
                note,
                people: people.err(),
            }),
        }
    }

    /// The title, one line.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The note, several lines.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// How many people come, 1 to 999, if known.
    pub fn people(&self) -> Option<u16> {
        self.people
    }
}

/// The texts as typed again, for a form to edit: no people is an empty text.
impl From<&BookingInfo> for RawBooking {
    fn from(info: &BookingInfo) -> RawBooking {
        RawBooking {
            title: info.title.clone(),
            note: info.note.clone(),
            people: info.people.map_or_default(|n| n.to_string()),
        }
    }
}

/// A booking as a form edits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingDraft {
    pub customer: Option<CustomerId>,
    pub day: Date,
    pub status: BookingStatus,
    /// Whether the booking is paid, whatever its status (ADR 0016).
    pub paid: bool,
    pub text: RawBooking,
}

/// A checked draft, ready to store as a new booking or as the edited one's new values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBooking {
    pub customer: CustomerId,
    /// The Berlin date of the booking and of all its entries.
    pub day: Date,
    pub status: BookingStatus,
    /// Whether the booking is paid, whatever its status (ADR 0016).
    pub paid: bool,
    pub details: BookingInfo,
}

impl BookingDraft {
    /// A draft for a new booking on `day`: confirmed and unpaid, for nobody yet, without texts.
    pub fn on(day: Date) -> BookingDraft {
        BookingDraft {
            customer: None,
            day,
            status: BookingStatus::default(),
            paid: false,
            text: RawBooking::default(),
        }
    }

    /// A draft to edit `booking`.
    pub fn from_booking(booking: &Booking) -> BookingDraft {
        BookingDraft {
            customer: Some(booking.customer),
            day: booking.day,
            status: booking.status,
            paid: booking.paid,
            text: RawBooking::from(&booking.details),
        }
    }

    /// The draft checked into a booking to store.
    ///
    /// # Errors
    /// [`BookingErrors`] with every problem: no customer, texts that are not valid ([`BookingInfo::parse`]).
    pub fn validate(&self) -> Result<NewBooking, BookingErrors> {
        match (self.customer, BookingInfo::parse(&self.text)) {
            (Some(customer), Ok(details)) => Ok(NewBooking {
                customer,
                day: self.day,
                status: self.status,
                paid: self.paid,
                details,
            }),
            (customer, details) => Err(BookingErrors {
                customer: customer.is_none(),
                ..details.err().unwrap_or_default()
            }),
        }
    }
}

/// A stored booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    pub id: BookingId,
    pub customer: CustomerId,
    /// The Berlin date of the booking and of all its entries.
    pub day: Date,
    pub status: BookingStatus,
    /// Whether the booking is paid, whatever its status (ADR 0016).
    pub paid: bool,
    pub details: BookingInfo,
}

/// A booking with what its entries take up, for lists of bookings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingSummary {
    pub booking: Booking,
    /// Its entries, earliest start first.
    pub entries: Vec<BookedEntry>,
}

/// An entry of a booking, as much of it as a list of bookings shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookedEntry {
    pub id: EntryId,
    pub studio: StudioId,
    pub time: TimeRange,
}

/// `time` moved to start on `to`, at the same times on the Berlin wall clock: an end at the midnight after the start's
/// day stays at that midnight (24:00), and times off the quarter-hour grid stay as they are. A time that happens twice
/// on `to` is the earlier one, as everywhere (ADR 0013).
///
/// `None` if the clock does not show one of the times on that day (02:00 to 03:00 on the spring-forward day), if the
/// end would not be after the start, or past the last day jiff knows.
pub fn moved_to_day(time: &TimeRange, to: Date) -> Option<TimeRange> {
    let start = berlin().to_datetime(time.start());
    let end = berlin().to_datetime(time.end());
    let end_day = to.checked_add(end.date().duration_since(start.date())).ok()?;
    TimeRange::new(
        first_instant(to.to_datetime(start.time()))?,
        first_instant(end_day.to_datetime(end.time()))?,
    )
}

/// The (first) instant the Berlin wall clock shows `wall`; `None` if it skips that time, or past jiff's instants.
fn first_instant(wall: DateTime) -> Option<Timestamp> {
    let found = berlin().to_ambiguous_timestamp(wall);
    match found.offset() {
        AmbiguousOffset::Gap { .. } => None,
        AmbiguousOffset::Unambiguous { .. } | AmbiguousOffset::Fold { .. } => found.earlier().ok(),
    }
}

#[cfg(test)]
mod tests;
