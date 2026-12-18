//! Tests of the number of people working and of the staffing conflicts between entries.

use rstest::rstest;

use super::*;

#[rstest]
#[case::zero(0, None)]
#[case::one(1, Some(1))]
#[case::nine(9, Some(9))]
#[case::ten(10, None)]
#[case::most(255, None)]
fn people_working_are_one_to_nine(#[case] n: u8, #[case] expected: Option<u8>) {
    assert_eq!(PeopleWorking::new(n).map(PeopleWorking::get), expected);
}

#[rstest]
#[case::fewer_than_the_fewest(PeopleWorking::MIN.fewer(), None)]
#[case::more_than_the_most(PeopleWorking::MAX.more(), None)]
#[case::fewer_than_two(PeopleWorking(2).fewer(), Some(1))]
#[case::more_than_eight(PeopleWorking(8).more(), Some(9))]
fn people_working_step_by_one_within_one_to_nine(#[case] stepped: Option<PeopleWorking>, #[case] expected: Option<u8>) {
    assert_eq!(stepped.map(PeopleWorking::get), expected);
}

#[test]
fn one_person_works_by_default() {
    assert_eq!(PeopleWorking::default().get(), 1);
}
