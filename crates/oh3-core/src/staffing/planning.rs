//! The studio's planning settings: the number of people working and the break after an entry, which the staffing rule
//! reads, and the rest days, which it does not (they are for the calendars and the website, ADR 0028).

use jiff::SignedDuration;

use crate::RestDays;

/// The number of people working, 1 to 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PeopleWorking(pub(super) u8);

impl PeopleWorking {
    /// One person, the fewest.
    pub const MIN: PeopleWorking = PeopleWorking(1);
    /// Nine people, the most.
    pub const MAX: PeopleWorking = PeopleWorking(9);

    /// `n` people, if `n` is 1 to 9.
    pub fn new(n: u8) -> Option<PeopleWorking> {
        (PeopleWorking::MIN.0..=PeopleWorking::MAX.0)
            .contains(&n)
            .then_some(PeopleWorking(n))
    }

    /// The number of people.
    pub fn get(self) -> u8 {
        self.0
    }

    /// One person fewer, unless this is [`PeopleWorking::MIN`].
    pub fn fewer(self) -> Option<PeopleWorking> {
        PeopleWorking::new(self.0.checked_sub(1)?)
    }

    /// One person more, unless this is [`PeopleWorking::MAX`].
    pub fn more(self) -> Option<PeopleWorking> {
        PeopleWorking::new(self.0.checked_add(1)?)
    }
}

/// One person.
impl Default for PeopleWorking {
    fn default() -> PeopleWorking {
        PeopleWorking::MIN
    }
}

/// How long an entry keeps its team member busy after it ends: the break before the next one, 5 to 60 minutes in steps
/// of 5 (ADR 0018, configurable break). Shorter where an entry of the same booking starts in it and takes that person on
/// (ADR 0018, same booking). The studio sets it; it is stored with the people working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BreakLength(pub(super) u8);

impl BreakLength {
    /// Five minutes, the shortest.
    pub const MIN: BreakLength = BreakLength(5);
    /// An hour, the longest.
    pub const MAX: BreakLength = BreakLength(60);
    /// The step between two lengths, in minutes.
    pub const STEP: u8 = 5;

    /// A break of `minutes`, if that is 5 to 60 and a multiple of 5.
    pub fn new(minutes: u8) -> Option<BreakLength> {
        ((BreakLength::MIN.0..=BreakLength::MAX.0).contains(&minutes) && minutes.is_multiple_of(BreakLength::STEP))
            .then_some(BreakLength(minutes))
    }

    /// The length in minutes.
    pub fn minutes(self) -> u8 {
        self.0
    }

    /// Five minutes shorter, unless this is [`BreakLength::MIN`].
    pub fn shorter(self) -> Option<BreakLength> {
        BreakLength::new(self.0.checked_sub(BreakLength::STEP)?)
    }

    /// Five minutes longer, unless this is [`BreakLength::MAX`].
    pub fn longer(self) -> Option<BreakLength> {
        BreakLength::new(self.0.checked_add(BreakLength::STEP)?)
    }

    /// The length as a duration.
    pub fn duration(self) -> SignedDuration {
        SignedDuration::from_mins(i64::from(self.0))
    }
}

/// Half an hour.
impl Default for BreakLength {
    fn default() -> BreakLength {
        BreakLength(30)
    }
}

/// The studio's planning settings, stored in the database so that every machine agrees: the number of people working
/// and the break after each entry, which the staffing rule reads, and the weekdays the studio is closed on, which it
/// does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Planning {
    pub people: PeopleWorking,
    pub break_length: BreakLength,
    pub rest_days: RestDays,
}
