//! Staffing conflicts: where more entries keep a team member busy than people are working (ADR 0018).

/// The number of people working, 1 to 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PeopleWorking(u8);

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

#[cfg(test)]
mod tests;
