use super::*;
use rstest::rstest;

/// The real delays: tried again after 5 minutes, a look at the clock at least once a minute.
const RETRY: Duration = Duration::from_secs(300);
const TICK: Duration = Duration::from_secs(60);

/// `hh:mm` or `hh:mm:ss` on 2026-12-19 in Berlin (winter time, +01:00).
fn at(time: &str) -> ZonedDateTime {
    let time = if time.len() == 5 {
        format!("{time}:00")
    } else {
        time.to_owned()
    };
    format!("2026-12-19T{time}+01:00")
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(oh3_core::berlin().clone())
}

/// A retry after a failure at 09:00 that trying again can help.
fn failed_at_nine() -> Retry {
    let mut retry = Retry::new(RETRY);
    retry.failed(&at("09:00"), true);
    retry
}

#[test]
fn nothing_is_due_before_a_failure() {
    let mut retry = Retry::new(RETRY);

    assert!(!retry.take_due(&at("23:59")));
    assert!(!retry.pending());
    assert!(!retry.stopped());
}

#[test]
fn a_retrying_failure_is_due_5_minutes_later() {
    let mut retry = failed_at_nine();

    assert!(retry.pending());
    assert!(!retry.take_due(&at("09:04:59")));
    assert!(retry.take_due(&at("09:05")));
}

#[test]
fn a_retry_is_due_once() {
    let mut retry = failed_at_nine();
    assert!(retry.take_due(&at("09:05")));

    assert!(!retry.pending());
    assert!(!retry.take_due(&at("09:20")));
}

#[test]
fn a_retry_that_fails_again_is_due_5_minutes_after_that() {
    let mut retry = failed_at_nine();
    assert!(retry.take_due(&at("09:05")));

    retry.failed(&at("09:05:30"), true);

    assert!(!retry.take_due(&at("09:10:29")));
    assert!(retry.take_due(&at("09:10:30")));
}

#[test]
fn a_success_ends_the_retries() {
    let mut retry = failed_at_nine();

    retry.succeeded();

    assert!(!retry.pending());
    assert!(!retry.take_due(&at("09:05")));
}

#[test]
fn a_failure_without_retries_stops_and_is_never_due() {
    let mut retry = Retry::new(RETRY);

    retry.failed(&at("09:00"), false);

    assert!(retry.stopped());
    assert!(!retry.pending());
    assert!(!retry.take_due(&at("23:59")));
}

#[test]
fn a_stop_ends_a_pending_retry() {
    let mut retry = failed_at_nine();

    retry.failed(&at("09:01"), false);

    assert!(retry.stopped());
    assert!(!retry.take_due(&at("09:05")));
}

#[rstest]
#[case::a_retry(true)]
#[case::a_stop(false)]
fn a_new_configuration_clears_the_retry_and_the_stop(#[case] retries: bool) {
    let mut retry = Retry::new(RETRY);
    retry.failed(&at("09:00"), retries);

    retry.reset();

    assert_eq!(retry, Retry::new(RETRY));
}

#[test]
fn a_clock_set_back_brings_the_retry_to_5_minutes_from_now() {
    let mut retry = failed_at_nine();

    assert!(!retry.take_due(&at("08:00")));

    assert!(retry.take_due(&at("08:05")));
}

#[test]
fn without_a_retry_the_thread_waits_a_tick() {
    assert_eq!(Retry::new(RETRY).wait(&at("09:00"), TICK), TICK);
}

#[rstest]
#[case::at_most_a_tick(at("09:00"), TICK)]
#[case::until_due(at("09:04:30"), Duration::from_secs(30))]
#[case::due_now(at("09:05"), Duration::ZERO)]
#[case::past(at("09:06"), Duration::ZERO)]
fn with_a_retry_the_thread_waits_until_it_is_due_and_at_most_a_tick(
    #[case] now: ZonedDateTime,
    #[case] wait: Duration,
) {
    assert_eq!(failed_at_nine().wait(&now, TICK), wait);
}
