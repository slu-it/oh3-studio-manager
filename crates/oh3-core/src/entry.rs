//! Entries: a studio taken for a time on one day, with a type, on its own or as part of a booking (ADR 0013, 0014).

mod details;
mod draft;

use uuid::Uuid;

use crate::studio::parse_name;
use crate::{BookingId, CustomerId, NameError, StudioId, TimeRange};

pub use details::{DetailErrors, EntryDetails, RawDetails};
pub use draft::{DraftErrors, EntryDraft, NewEntry, StudioError, TimeError};

/// The most characters an entry type name may have, counted as Unicode scalar values after trimming.
pub const MAX_TYPE_NAME_CHARS: usize = 50;

/// Identifies an entry: a UUID version 7 made by the app (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(pub Uuid);

impl EntryId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> EntryId {
        EntryId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for EntryId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// Identifies an entry type: a UUID version 7 made by the app (ADR 0011); the seed types have fixed ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryTypeId(pub Uuid);

impl EntryTypeId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> EntryTypeId {
        EntryTypeId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for EntryTypeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// The entry types a new database starts with, in this order. Their ids are fixed UUID version 7s: the timestamp of
/// 2026-12-13 00:00:00 UTC and a counter 1 to 5 in the random part. The baseline migration inserts exactly these.
pub const SEED_ENTRY_TYPES: [(EntryTypeId, &str); 5] = [
    (
        EntryTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0001)),
        "Fotoshooting",
    ),
    (
        EntryTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0002)),
        "Mietstudio",
    ),
    (
        EntryTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0003)),
        "All-You-Can-Shoot",
    ),
    (
        EntryTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0004)),
        "Blockiert",
    ),
    (
        EntryTypeId(Uuid::from_u128(0x01a2_6cb3_0000_7000_8000_0000_0000_0005)),
        "Event",
    ),
];

/// One of the five tone-on-tone patterns an entry type's entries are drawn with (ADR 0015). No geometry here: the app
/// owns how each is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TypePattern {
    #[default]
    Plain,
    Stripes,
    ReverseStripes,
    Dots,
    WideStripes,
}

impl TypePattern {
    /// Every pattern in the picker's order.
    pub const ALL: [TypePattern; 5] = [
        TypePattern::Plain,
        TypePattern::Stripes,
        TypePattern::ReverseStripes,
        TypePattern::Dots,
        TypePattern::WideStripes,
    ];

    /// The lowercase English key the database stores. It must never change for a released pattern.
    pub fn key(self) -> &'static str {
        match self {
            TypePattern::Plain => "plain",
            TypePattern::Stripes => "stripes",
            TypePattern::ReverseStripes => "reverse_stripes",
            TypePattern::Dots => "dots",
            TypePattern::WideStripes => "wide_stripes",
        }
    }

    /// The pattern with this exact key (case-sensitive); the inverse of [`TypePattern::key`].
    pub fn from_key(key: &str) -> Option<TypePattern> {
        TypePattern::ALL.into_iter().find(|p| p.key() == key)
    }
}

/// What an entry of a type means for the team (ADR 0023): the planning role the staffing rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StaffingRole {
    /// An entry keeps one team member busy for its whole time and the break after it (ADR 0018).
    Binds,
    /// An entry needs somebody free while it runs: it is warned where every person working is bound.
    #[default]
    NeedsFree,
    /// An entry only blocks time: it is never counted and never warned.
    Marker,
}

impl StaffingRole {
    /// Every role, in the order the type sheet offers them.
    pub const ALL: [StaffingRole; 3] = [StaffingRole::Binds, StaffingRole::NeedsFree, StaffingRole::Marker];

    /// The lowercase English key the database stores. It must never change for a released role.
    pub fn key(self) -> &'static str {
        match self {
            StaffingRole::Binds => "binds",
            StaffingRole::NeedsFree => "free",
            StaffingRole::Marker => "marker",
        }
    }

    /// The role with this exact key (case-sensitive); the inverse of [`StaffingRole::key`].
    pub fn from_key(key: &str) -> Option<StaffingRole> {
        StaffingRole::ALL.into_iter().find(|role| role.key() == key)
    }
}

/// A stored entry type: its name, the pattern its entries are drawn with, and whether its entries take a team member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryType {
    pub id: EntryTypeId,
    pub name: TypeName,
    pub pattern: TypePattern,
    /// Whether an entry of this type keeps one team member busy for the whole entry plus the break (ADR 0018).
    pub needs_person: bool,
}

/// What adding or updating an entry type writes: all of it but its id and its place in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeFields {
    pub name: TypeName,
    pub pattern: TypePattern,
    /// Whether an entry of this type keeps one team member busy (ADR 0018).
    pub needs_person: bool,
}

/// A valid entry type name: one line, trimmed, 1 to [`MAX_TYPE_NAME_CHARS`] characters.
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

/// Who an entry is for: either it stands alone, or it is part of a booking and for that booking's customer. Never both
/// (ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryLink {
    /// On its own, for a customer if one is known.
    Standalone(Option<CustomerId>),
    /// Part of a booking, on the booking's day.
    Booking(BookingId),
}

impl EntryLink {
    /// The booking the entry is part of; `None` for a standalone entry.
    pub fn booking(&self) -> Option<BookingId> {
        match *self {
            EntryLink::Standalone(_) => None,
            EntryLink::Booking(id) => Some(id),
        }
    }
}

/// A stored entry: one studio, one span of time, an optional type, who it is for, and the details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarEntry {
    pub id: EntryId,
    pub studio: StudioId,
    pub kind: Option<EntryTypeId>,
    pub time: TimeRange,
    pub link: EntryLink,
    pub details: EntryDetails,
}

/// The entries of `studio` that share time with `time`, earliest start first, leaving out `except` (the entry being
/// edited). Entries that only touch (one ends where the other starts) do not overlap.
pub fn overlapping<'a>(
    time: &TimeRange,
    studio: StudioId,
    except: Option<EntryId>,
    entries: &'a [CalendarEntry],
) -> Vec<&'a CalendarEntry> {
    let mut found: Vec<&CalendarEntry> = entries
        .iter()
        .filter(|entry| entry.studio == studio && Some(entry.id) != except && entry.time.overlaps(time))
        .collect();
    found.sort_by_key(|entry| entry.time.start());
    found
}

#[cfg(test)]
mod tests;
