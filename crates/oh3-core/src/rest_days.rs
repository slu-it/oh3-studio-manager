//! The studio's rest days ("Ruhetage"): the weekdays it is closed on, and the rule which dates they close (ADR 0028).

use jiff::civil::{Date, Weekday};

/// The weekdays the studio is closed on. Bit 0 is Monday, bit 6 Sunday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RestDays(u8);

impl RestDays {
    /// No rest day, the default.
    pub const NONE: RestDays = RestDays(0);

    /// The set stored as `bits`; `None` above 127, which names no weekdays.
    pub fn from_bits(bits: u8) -> Option<RestDays> {
        (bits <= 127).then_some(RestDays(bits))
    }

    /// The set as its bits, 0 to 127: what the database stores.
    pub fn bits(self) -> u8 {
        self.0
    }

    /// Whether `day` is in the set.
    pub fn contains(self, day: Weekday) -> bool {
        self.0 & bit(day) != 0
    }

    /// The set with `day` on (`rest`) or off, the other days kept.
    #[must_use]
    pub fn with(self, day: Weekday, rest: bool) -> RestDays {
        RestDays(if rest { self.0 | bit(day) } else { self.0 & !bit(day) })
    }

    /// The days of the set in week order, Monday first.
    pub fn iter(self) -> impl Iterator<Item = Weekday> {
        Weekday::Monday
            .cycle_forward()
            .take(7)
            .filter(move |day| self.contains(*day))
    }

    /// Whether `date` is a rest day: its weekday is in the set and it is `today` or later. The past is never one, so a
    /// changed set leaves it as it was.
    pub fn applies(self, date: Date, today: Date) -> bool {
        self.contains(date.weekday()) && date >= today
    }
}

/// The bit of `day`: the one place that says which bit stands for which weekday.
fn bit(day: Weekday) -> u8 {
    1 << day.to_monday_zero_offset()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use rstest::rstest;

    const MONDAY: u8 = 1;
    const SUNDAY: u8 = 64;

    #[rstest]
    #[case::none(0, Some(0))]
    #[case::all_seven(127, Some(127))]
    #[case::one_too_many(128, None)]
    #[case::every_bit(255, None)]
    fn bits_up_to_127_are_a_set_of_weekdays(#[case] bits: u8, #[case] expected: Option<u8>) {
        assert_eq!(RestDays::from_bits(bits).map(RestDays::bits), expected);
    }

    #[rstest]
    #[case::monday_on(0, Weekday::Monday, true, MONDAY)]
    #[case::sunday_on(0, Weekday::Sunday, true, SUNDAY)]
    #[case::sunday_on_beside_monday(MONDAY, Weekday::Sunday, true, MONDAY | SUNDAY)]
    #[case::monday_on_again(MONDAY, Weekday::Monday, true, MONDAY)]
    #[case::monday_off(127, Weekday::Monday, false, 126)]
    #[case::sunday_off(127, Weekday::Sunday, false, 63)]
    #[case::monday_off_when_not_set(SUNDAY, Weekday::Monday, false, SUNDAY)]
    fn a_day_is_set_on_or_off_and_the_others_stay(
        #[case] before: u8,
        #[case] day: Weekday,
        #[case] rest: bool,
        #[case] expected: u8,
    ) {
        assert_eq!(RestDays(before).with(day, rest), RestDays(expected));
    }

    #[test]
    fn the_days_come_in_week_order_whatever_order_they_were_set_in() {
        let days = [Weekday::Sunday, Weekday::Monday, Weekday::Wednesday]
            .into_iter()
            .fold(RestDays::NONE, |days, day| days.with(day, true));

        assert_eq!(
            days.iter().collect::<Vec<_>>(),
            [Weekday::Monday, Weekday::Wednesday, Weekday::Sunday]
        );
    }

    /// A Monday.
    const TODAY: Date = date(2026, 12, 28);

    #[rstest]
    #[case::today_itself(MONDAY, TODAY, true)]
    #[case::tomorrow(2, date(2026, 12, 29), true)]
    #[case::the_same_weekday_next_week(MONDAY, date(2027, 1, 4), true)]
    #[case::the_same_weekday_last_week(MONDAY, date(2026, 12, 21), false)]
    #[case::a_weekday_not_selected(MONDAY, date(2026, 12, 29), false)]
    #[case::none_selected(0, TODAY, false)]
    #[case::all_seven_on_the_coming_sunday(127, date(2027, 1, 3), true)]
    #[case::all_seven_yesterday(127, date(2026, 12, 27), false)]
    fn a_date_is_a_rest_day_when_its_weekday_is_selected_and_it_is_not_past(
        #[case] days: u8,
        #[case] day: Date,
        #[case] expected: bool,
    ) {
        assert_eq!(RestDays(days).applies(day, TODAY), expected);
    }
}
