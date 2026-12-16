//! The entry sheet's draft: what the user edits, checked into an entry to store.

use jiff::civil::Date;

use super::{CalendarEntry, DetailErrors, EntryDetails, EntryLink, EntryTypeId, RawDetails};
use crate::{Quarter, StudioId, TimeRange, at, floor_quarter, local};

/// An entry as the sheet edits it: one day, a start and an end on the quarter-hour grid, text as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDraft {
    pub studio: Option<StudioId>,
    pub kind: Option<EntryTypeId>,
    pub date: Date,
    pub start: Quarter,
    pub end: Quarter,
    pub link: EntryLink,
    pub details: RawDetails,
}

/// A checked draft, ready to store as a new entry or as the edited one's new values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub studio: StudioId,
    pub kind: Option<EntryTypeId>,
    pub time: TimeRange,
    pub link: EntryLink,
    pub details: EntryDetails,
}

/// Why the draft's studio is not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioError {
    /// No studio is picked.
    NoStudio,
}

/// Why the draft's time is not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeError {
    /// The end is not after the start, also when both are the same instant (the spring-forward gap).
    EndNotAfterStart,
    /// The start is 24:00.
    StartAtMidnightEnd,
}

/// Everything wrong with a draft, so the sheet can show it all at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftErrors {
    pub studio: Option<StudioError>,
    pub time: Option<TimeError>,
    pub details: DetailErrors,
}

impl EntryDraft {
    /// A draft for a new entry on `date` from `start`, one hour long or up to 24:00, on its own and for no
    /// customer.
    pub fn new_at(studio: Option<StudioId>, date: Date, start: Quarter) -> EntryDraft {
        let end = Quarter::new(start.index() + 4).unwrap_or(Quarter::END_OF_DAY);
        EntryDraft {
            studio,
            kind: None,
            date,
            start,
            end,
            link: EntryLink::Standalone(None),
            details: RawDetails::default(),
        }
    }

    /// A draft to edit `entry`: its Berlin date and wall-clock quarters, times off the grid floored to the quarter.
    /// An end on a later day (the next midnight) is 24:00.
    pub fn from_entry(entry: &CalendarEntry) -> EntryDraft {
        let (date, start) = local(entry.time.start());
        let (end_date, end) = local(entry.time.end());
        let end = if end_date == date {
            floor_quarter(f32::from(end))
        } else {
            Quarter::END_OF_DAY
        };
        EntryDraft {
            studio: Some(entry.studio),
            kind: entry.kind,
            date,
            start: floor_quarter(f32::from(start)),
            end,
            link: entry.link,
            details: RawDetails::from(&entry.details),
        }
    }

    /// The draft checked into an entry to store: start and end are Berlin wall-clock times on the draft's date (a
    /// time in the spring-forward gap is read an hour later, one in the repeated hour as the earlier).
    ///
    /// # Errors
    /// [`DraftErrors`] with every problem: no studio, a time that is not valid, details that are not valid.
    pub fn validate(&self) -> Result<NewEntry, DraftErrors> {
        let studio = self.studio.ok_or(StudioError::NoStudio);
        let time = self.time();
        let details = EntryDetails::parse(&self.details);
        match (studio, time, details) {
            (Ok(studio), Ok(time), Ok(details)) => Ok(NewEntry {
                studio,
                kind: self.kind,
                time,
                link: self.link,
                details,
            }),
            (studio, time, details) => Err(DraftErrors {
                studio: studio.err(),
                time: time.err(),
                details: details.err().unwrap_or_default(),
            }),
        }
    }

    /// The draft's start and end as a time range, whatever else is wrong with the draft: the sheet needs it for the
    /// overlap warning while the details are still invalid.
    ///
    /// # Errors
    /// [`TimeError`] when the start is 24:00 or the end is not after the start.
    pub fn time(&self) -> Result<TimeRange, TimeError> {
        if self.start == Quarter::END_OF_DAY {
            return Err(TimeError::StartAtMidnightEnd);
        }
        TimeRange::new(at(self.date, self.start), at(self.date, self.end)).ok_or(TimeError::EndNotAfterStart)
    }
}

#[cfg(test)]
mod tests;
