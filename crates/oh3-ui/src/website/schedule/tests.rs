use super::*;
use jiff::civil::date;
use rstest::rstest;

/// The real delays: quiet 3 minutes, the answer given up after 5, a look at the clock at least once a minute.
const QUIET: Duration = Duration::from_secs(180);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(300);
const TICK: Duration = Duration::from_secs(60);

/// An instant with its offset ("2026-03-29T00:00:00+01:00"), in Berlin.
fn instant(text: &str) -> ZonedDateTime {
    text.parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(oh3_core::berlin().clone())
}

/// `hh:mm` or `hh:mm:ss` on 2026-12-19 in Berlin (winter time, +01:00).
fn at(time: &str) -> ZonedDateTime {
    let time = if time.len() == 5 {
        format!("{time}:00")
    } else {
        time.to_owned()
    };
    instant(&format!("2026-12-19T{time}+01:00"))
}

const DAY: Date = date(2026, 12, 19);

/// A session whose `Due` at start went out at `start` and was answered.
fn answered_at(start: &ZonedDateTime) -> Schedule {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(start), Some(start.date()));
    assert!(!schedule.answered());
    schedule
}

/// A session at 08:00 whose `Due` at start was answered.
fn answered() -> Schedule {
    answered_at(&at("08:00"))
}

#[test]
fn the_calendars_are_due_at_start() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);

    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
}

#[test]
fn after_an_answered_due_nothing_is_due_the_same_day() {
    let mut schedule = answered();

    assert_eq!(schedule.take_due(&at("23:59:59")), None);
}

#[test]
fn a_change_is_due_quiet_after_it() {
    let mut schedule = answered();

    schedule.changed(&at("09:00"));

    assert_eq!(schedule.take_due(&at("09:02:59")), None);
    assert_eq!(schedule.take_due(&at("09:03")), Some(DAY));
}

#[test]
fn every_change_starts_the_quiet_again() {
    let mut schedule = answered();
    schedule.changed(&at("09:00"));

    schedule.changed(&at("09:02"));

    assert_eq!(schedule.take_due(&at("09:04:59")), None);
    assert_eq!(schedule.take_due(&at("09:05")), Some(DAY));
}

#[test]
fn a_change_is_due_once() {
    let mut schedule = answered();
    schedule.changed(&at("09:00"));
    assert_eq!(schedule.take_due(&at("09:03")), Some(DAY));
    schedule.answered();

    assert_eq!(schedule.take_due(&at("09:10")), None);
}

#[rstest]
#[case::midnight("2026-12-19T23:59:00+01:00", "2026-12-20T00:00:00+01:00", date(2026, 12, 20))]
#[case::spring_forward_night("2026-03-28T23:59:00+01:00", "2026-03-29T00:00:00+01:00", date(2026, 3, 29))]
#[case::after_the_spring_forward_gap("2026-03-29T01:59:00+01:00", "2026-03-30T00:00:00+02:00", date(2026, 3, 30))]
#[case::fall_back_night("2026-10-24T23:59:00+02:00", "2026-10-25T00:00:00+02:00", date(2026, 10, 25))]
#[case::after_the_repeated_hour("2026-10-25T02:30:00+01:00", "2026-10-26T00:00:00+01:00", date(2026, 10, 26))]
fn a_new_berlin_date_is_due(#[case] last: &str, #[case] next: &str, #[case] today: Date) {
    let mut schedule = answered_at(&instant(last));

    assert_eq!(schedule.take_due(&instant(next)), Some(today));
}

#[test]
fn now_is_due_at_once_and_manual() {
    let mut schedule = answered();

    schedule.asked_now();

    assert_eq!(schedule.take_due(&at("09:00")), Some(DAY));
    assert!(schedule.answered());
}

#[test]
fn a_due_after_a_manual_one_is_not_manual() {
    let mut schedule = answered();
    schedule.asked_now();
    assert_eq!(schedule.take_due(&at("09:00")), Some(DAY));
    assert!(schedule.answered());
    schedule.changed(&at("09:00"));

    assert_eq!(schedule.take_due(&at("09:03")), Some(DAY));
    assert!(!schedule.answered());
}

#[test]
fn a_due_at_once_covers_the_change_before_it() {
    let mut schedule = answered();
    schedule.changed(&at("09:00"));
    schedule.asked_now();
    assert_eq!(schedule.take_due(&at("09:01")), Some(DAY));
    schedule.answered();

    assert_eq!(schedule.take_due(&at("09:03")), None);
}

#[test]
fn nothing_is_due_while_a_due_is_out() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));

    schedule.changed(&at("08:00"));
    schedule.asked_now();

    assert_eq!(schedule.take_due(&at("08:04")), None);
}

#[test]
fn a_new_date_while_a_due_is_out_is_not_due() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("23:58")), Some(DAY));

    assert_eq!(schedule.take_due(&instant("2026-12-20T00:00:00+01:00")), None);
}

#[test]
fn a_change_while_a_due_is_out_is_due_quiet_after_it_once_answered() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
    schedule.changed(&at("08:01"));

    assert!(!schedule.answered());

    assert_eq!(schedule.take_due(&at("08:03:59")), None);
    assert_eq!(schedule.take_due(&at("08:04")), Some(DAY));
}

#[test]
fn a_change_past_its_quiet_while_a_due_is_out_is_due_at_the_answer() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
    schedule.changed(&at("08:00"));
    assert_eq!(schedule.take_due(&at("08:04")), None);

    schedule.answered();

    assert_eq!(schedule.take_due(&at("08:04")), Some(DAY));
}

#[test]
fn now_while_a_due_is_out_is_due_at_once_after_the_answer_and_manual() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
    schedule.asked_now();

    assert!(!schedule.answered(), "the due at start was not manual");

    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
    assert!(schedule.answered());
}

#[test]
fn an_answer_without_a_due_out_is_not_manual() {
    let mut schedule = answered();
    schedule.asked_now();

    assert!(!schedule.answered());
}

#[test]
fn an_answer_that_does_not_come_is_given_up_and_due_again_at_once() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));

    assert_eq!(schedule.take_due(&at("08:04:59")), None);
    assert_eq!(schedule.take_due(&at("08:05")), Some(DAY));
    assert!(!schedule.answered(), "the due at start was not manual");
}

#[test]
fn a_manual_due_given_up_is_due_again_manual() {
    let mut schedule = answered();
    schedule.asked_now();
    assert_eq!(schedule.take_due(&at("09:00")), Some(DAY));

    assert_eq!(schedule.take_due(&at("09:05")), Some(DAY));

    assert!(schedule.answered(), "the request the user made was never answered");
}

#[test]
fn now_asked_again_while_a_manual_due_is_out_stays_manual_when_it_is_given_up() {
    let mut schedule = answered();
    schedule.asked_now();
    assert_eq!(schedule.take_due(&at("09:00")), Some(DAY));
    schedule.asked_now();

    assert_eq!(schedule.take_due(&at("09:05")), Some(DAY));

    assert!(schedule.answered());
}

#[test]
fn a_clock_set_back_brings_a_change_to_quiet_from_now() {
    let mut schedule = answered_at(&at("06:00"));
    schedule.changed(&at("09:00"));

    assert_eq!(schedule.take_due(&at("08:00")), None);

    assert_eq!(schedule.take_due(&at("08:03")), Some(DAY));
}

#[test]
fn a_clock_set_back_brings_the_answer_timeout_to_from_now() {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("09:00")), Some(DAY));

    assert_eq!(schedule.take_due(&at("08:00")), None);

    assert_eq!(schedule.take_due(&at("08:05")), Some(DAY));
}

#[test]
fn the_thread_does_not_wait_while_due() {
    let schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);

    assert_eq!(schedule.wait(&at("08:00"), TICK), Duration::ZERO);
}

#[test]
fn with_nothing_pending_the_thread_waits_a_tick() {
    let schedule = answered();

    assert_eq!(schedule.wait(&at("09:00"), TICK), TICK);
}

#[rstest]
#[case::until_due(at("09:02:30"), Duration::from_secs(30))]
#[case::at_most_a_tick(at("09:00"), TICK)]
#[case::due_now(at("09:03"), Duration::ZERO)]
fn after_a_change_the_thread_waits_until_due_and_at_most_a_tick(#[case] now: ZonedDateTime, #[case] wait: Duration) {
    let mut schedule = answered();
    schedule.changed(&at("09:00"));

    assert_eq!(schedule.wait(&now, TICK), wait);
}

#[rstest]
#[case::a_tick(at("08:00"), TICK)]
#[case::until_given_up(at("08:04:30"), Duration::from_secs(30))]
fn while_a_due_is_out_the_thread_waits_until_it_is_given_up_and_at_most_a_tick(
    #[case] now: ZonedDateTime,
    #[case] wait: Duration,
) {
    let mut schedule = Schedule::new(QUIET, ANSWER_TIMEOUT);
    assert_eq!(schedule.take_due(&at("08:00")), Some(DAY));
    schedule.changed(&at("08:00"));
    schedule.asked_now();

    assert_eq!(schedule.wait(&now, TICK), wait);
}

#[test]
fn nothing_is_pending_once_the_due_at_start_is_answered() {
    assert!(!answered().pending());
}

#[test]
fn a_change_waiting_for_its_quiet_is_pending() {
    let mut schedule = answered();

    schedule.changed(&at("09:00"));

    assert!(schedule.pending());
}

#[test]
fn a_due_whose_answer_has_not_come_is_pending_until_it_comes() {
    let mut schedule = answered();
    schedule.changed(&at("09:00"));
    assert_eq!(schedule.take_due(&at("09:03")), Some(DAY));

    assert!(schedule.pending(), "the answer is out");
    schedule.answered();
    assert!(!schedule.pending());
}
