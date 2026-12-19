//! The break after an entry: its length is the studio's setting (ADR 0018, configurable break).

use super::*;

#[rstest]
#[case::nothing(0, None)]
#[case::four(4, None)]
#[case::the_shortest(5, Some(5))]
#[case::seven(7, None)]
#[case::half_an_hour(30, Some(30))]
#[case::an_hour(60, Some(60))]
#[case::sixty_one(61, None)]
#[case::sixty_five(65, None)]
#[case::most(255, None)]
fn a_break_lasts_five_to_sixty_minutes_in_steps_of_five(#[case] minutes: u8, #[case] expected: Option<u8>) {
    assert_eq!(BreakLength::new(minutes).map(BreakLength::minutes), expected);
}

#[rstest]
#[case::shorter_than_the_shortest(BreakLength::MIN.shorter(), None)]
#[case::longer_than_the_longest(BreakLength::MAX.longer(), None)]
#[case::shorter_than_ten(BreakLength(10).shorter(), Some(5))]
#[case::longer_than_thirty(BreakLength(30).longer(), Some(35))]
#[case::shorter_than_thirty(BreakLength(30).shorter(), Some(25))]
#[case::longer_than_fifty_five(BreakLength(55).longer(), Some(60))]
fn a_break_steps_by_five_minutes_within_five_to_sixty(
    #[case] stepped: Option<BreakLength>,
    #[case] expected: Option<u8>,
) {
    assert_eq!(stepped.map(BreakLength::minutes), expected);
}

#[test]
fn a_break_lasts_half_an_hour_by_default() {
    assert_eq!(BreakLength::default().minutes(), 30);
}

#[rstest]
#[case::the_shortest(BreakLength::MIN, 5)]
#[case::the_default(BreakLength::default(), 30)]
#[case::the_longest(BreakLength::MAX, 60)]
fn a_break_lasts_its_minutes(#[case] length: BreakLength, #[case] minutes: i64) {
    assert_eq!(length.duration(), jiff::SignedDuration::from_mins(minutes));
}
