use super::*;
use rstest::rstest;

/// The real tick: the thread looks at the clock at least once a minute.
const TICK: Duration = Duration::from_secs(60);

/// `hh:mm` or `hh:mm:ss` on 2026-12-19 in Berlin (winter time, +01:00).
fn at(time: &str) -> Timestamp {
    let time = if time.len() == 5 {
        format!("{time}:00")
    } else {
        time.to_owned()
    };
    format!("2026-12-19T{time}+01:00").parse().unwrap()
}

/// A session started at 08:00 with an hour's interval whose first backup ran at 09:00.
fn backed_up_at_nine() -> Schedule {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);
    assert!(schedule.take_due(at("09:00")));
    schedule.backed_up(at("09:00"));
    schedule
}

#[test]
fn the_first_backup_is_due_one_interval_after_the_start() {
    let schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert_eq!(schedule.due(), Some(at("09:00")));
}

#[test]
fn nothing_is_due_before_the_due_time() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert!(!schedule.take_due(at("08:59:59")));
    assert_eq!(schedule.due(), Some(at("09:00")));
}

#[test]
fn a_late_tick_keeps_the_next_due_time_on_the_grid() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert!(schedule.take_due(at("09:00:30")));

    assert_eq!(schedule.due(), Some(at("10:00")));
}

#[test]
fn after_a_long_sleep_one_backup_runs_and_the_next_is_one_interval_later() {
    let mut schedule = backed_up_at_nine();

    assert!(schedule.take_due(at("13:10")), "the backup missed while asleep");
    assert!(!schedule.take_due(at("13:10")), "a missed slot was caught up");

    assert_eq!(schedule.due(), Some(at("14:10")));
}

#[test]
fn a_run_exactly_one_interval_late_is_due_one_interval_after_it() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert!(schedule.take_due(at("10:00")));

    assert_eq!(schedule.due(), Some(at("11:00")));
}

#[rstest]
#[case::past_runs_now(BackupInterval::Minutes15, at("09:20"))]
#[case::longer(BackupInterval::Hours4, at("13:00"))]
fn a_changed_interval_counts_from_the_last_backup(#[case] interval: BackupInterval, #[case] due: Timestamp) {
    let mut schedule = backed_up_at_nine();

    schedule.set_interval(interval, at("09:20"));

    assert_eq!(schedule.due(), Some(due));
}

#[test]
fn a_changed_interval_that_is_past_is_due_at_once() {
    let mut schedule = backed_up_at_nine();
    schedule.set_interval(BackupInterval::Minutes15, at("09:20"));

    assert!(schedule.take_due(at("09:20")));

    assert_eq!(schedule.due(), Some(at("09:35")));
}

#[test]
fn a_changed_interval_without_a_backup_counts_from_the_start() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    schedule.set_interval(BackupInterval::Minutes30, at("08:10"));

    assert_eq!(schedule.due(), Some(at("08:30")));
}

#[test]
fn off_is_never_due_and_waits_a_tick() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Off);

    assert_eq!(schedule.due(), None);
    assert!(!schedule.take_due(at("23:59")));
    assert_eq!(schedule.wait(at("23:59"), TICK), TICK);
}

#[test]
fn turning_the_interval_off_ends_the_due_time() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    schedule.set_interval(BackupInterval::Off, at("08:10"));

    assert_eq!(schedule.due(), None);
    assert!(!schedule.take_due(at("23:59")));
}

#[test]
fn turning_an_hour_on_an_hour_after_the_last_backup_runs_at_once() {
    let mut schedule = backed_up_at_nine();
    schedule.set_interval(BackupInterval::Off, at("09:10"));

    schedule.set_interval(BackupInterval::Hour1, at("10:00"));

    assert_eq!(schedule.due(), Some(at("10:00")));
    assert!(schedule.take_due(at("10:00")));
}

#[test]
fn a_clock_set_back_brings_the_due_time_to_one_interval_from_now() {
    let mut schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert!(!schedule.take_due(at("06:00")));

    assert_eq!(schedule.due(), Some(at("07:00")));
}

#[test]
fn a_clock_set_back_before_the_last_backup_gives_a_changed_interval_one_interval_from_now() {
    let mut schedule = backed_up_at_nine();

    schedule.set_interval(BackupInterval::Minutes30, at("06:00"));

    assert_eq!(schedule.due(), Some(at("06:30")));
}

#[rstest]
#[case::until_due(at("08:59:50"), Duration::from_secs(10))]
#[case::at_most_a_tick(at("08:30"), TICK)]
#[case::due_now(at("09:00"), Duration::ZERO)]
#[case::overdue(at("09:30"), Duration::ZERO)]
fn the_thread_waits_until_due_and_at_most_a_tick(#[case] now: Timestamp, #[case] wait: Duration) {
    let schedule = Schedule::new(at("08:00"), BackupInterval::Hour1);

    assert_eq!(schedule.wait(now, TICK), wait);
}
