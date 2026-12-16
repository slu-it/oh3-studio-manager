//! Tests of bookings: the status keys, the checked texts, the draft, and moving an entry's time to another day.

use jiff::Timestamp;
use jiff::civil::date;
use rstest::rstest;

use super::*;

#[test]
fn new_ids_are_uuid_version_7() {
    assert_eq!(BookingId::new().0.get_version_num(), 7);
}

// uuid's now_v7 orders the ids one process makes, even in the same millisecond (see StudioId's test).
#[test]
fn ids_made_later_compare_greater() {
    let ids: Vec<BookingId> = (0..1000).map(|_| BookingId::new()).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

#[test]
fn an_id_reads_as_the_hyphenated_uuid() {
    let id = BookingId(Uuid::from_u128(0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc));

    assert_eq!(id.to_string(), "0193b3c4-8f5e-7a3b-9c4d-123456789abc");
}

#[test]
fn the_status_keys_are_in_the_usual_order() {
    let keys: Vec<&str> = BookingStatus::ALL.iter().map(|status| status.key()).collect();

    assert_eq!(keys, ["requested", "confirmed", "paid", "done", "cancelled"]);
}

#[test]
fn every_status_is_found_again_by_its_key() {
    let found = BookingStatus::ALL.map(|status| BookingStatus::from_key(status.key()));

    assert_eq!(found, BookingStatus::ALL.map(Some));
}

#[rstest]
#[case::capitalised("Paid")]
#[case::empty("")]
#[case::unknown("deleted")]
#[case::leading_space(" paid")]
fn other_texts_are_no_status_key(#[case] key: &str) {
    assert_eq!(BookingStatus::from_key(key), None);
}

#[test]
fn a_new_booking_is_confirmed() {
    assert_eq!(BookingStatus::default(), BookingStatus::Confirmed);
}

#[test]
fn a_draft_on_a_day_is_confirmed_for_nobody_and_without_texts() {
    let expected = BookingDraft {
        status: BookingStatus::Confirmed,
        ..draft(None, RawBooking::default())
    };

    assert_eq!(BookingDraft::on(expected.day), expected);
}

#[test]
fn only_a_cancelled_booking_takes_up_no_time() {
    assert_eq!(
        BookingStatus::ALL.map(BookingStatus::occupies),
        [true, true, true, true, false]
    );
}

fn raw(title: &str, note: &str, people: &str) -> RawBooking {
    RawBooking {
        title: title.to_owned(),
        note: note.to_owned(),
        people: people.to_owned(),
    }
}

/// The cleaned title, note and people, or the errors.
fn parsed(raw: &RawBooking) -> Result<(String, String, Option<u16>), BookingErrors> {
    BookingInfo::parse(raw).map(|info| (info.title().to_owned(), info.note().to_owned(), info.people()))
}

#[rstest]
#[case::nothing(raw("", "", ""), ("", "", None))]
#[case::everything(raw("Hochzeit", "Blumen", "40"), ("Hochzeit", "Blumen", Some(40)))]
#[case::control_characters(raw(" a\tb\0c\r\nd ", "\n a\r\nb\rc\td\0e \n", " \t7\n"), ("a b c  d", "a\nb\nc d e", Some(7)))]
// U+202E (right-to-left override) is a format character, not a control character: it is kept.
#[case::rtl_override(raw("a\u{202E}b", "a\u{202E}b", ""), ("a\u{202E}b", "a\u{202E}b", None))]
#[case::only_whitespace(raw(" \t", "\r\n ", "  "), ("", "", None))]
fn the_texts_are_cleaned(#[case] raw: RawBooking, #[case] (title, note, people): (&str, &str, Option<u16>)) {
    assert_eq!(parsed(&raw), Ok((title.to_owned(), note.to_owned(), people)));
}

#[test]
fn the_texts_may_be_as_long_as_their_limits() {
    let (title, note) = ("ä".repeat(100), "ä".repeat(2000));

    assert_eq!(parsed(&raw(&title, &note, "")), Ok((title, note, None)));
}

#[rstest]
#[case::just_over(101, 2001)]
#[case::far_over(10_000, 10_000)]
fn every_problem_of_the_texts_is_reported_at_once(#[case] title_chars: usize, #[case] note_chars: usize) {
    let raw = raw(&"ä".repeat(title_chars), &"ä".repeat(note_chars), "0");

    assert_eq!(
        parsed(&raw),
        Err(BookingErrors {
            customer: false,
            title: Some(FieldError::TooLong { max: 100 }),
            note: Some(FieldError::TooLong { max: 2000 }),
            people: Some(FieldError::InvalidPeople),
        })
    );
}

#[rstest]
#[case::title(raw(&"a".repeat(101), "", ""), BookingErrors { title: Some(FieldError::TooLong { max: 100 }), ..BookingErrors::default() })]
#[case::note(raw("", &"a".repeat(2001), ""), BookingErrors { note: Some(FieldError::TooLong { max: 2000 }), ..BookingErrors::default() })]
fn one_problem_is_enough(#[case] raw: RawBooking, #[case] errors: BookingErrors) {
    assert_eq!(parsed(&raw), Err(errors));
}

#[rstest]
#[case::one("1", 1)]
#[case::max("999", 999)]
#[case::leading_zeros("007", 7)]
fn people_are_1_to_999(#[case] people: &str, #[case] count: u16) {
    assert_eq!(
        parsed(&raw("", "", people)).map(|(_, _, people)| people),
        Ok(Some(count))
    );
}

#[rstest]
#[case::zero("0")]
#[case::thousand("1000")]
#[case::too_big_for_u16("70000")]
#[case::negative("-1")]
#[case::fraction("1.5")]
#[case::plus_sign("+3")]
#[case::letters("abc")]
#[case::inner_space("1 2")]
#[case::arabic_indic_digit("\u{663}")]
#[case::ten_thousand_digits(&"9".repeat(10_000))]
fn other_people_counts_are_invalid(#[case] people: &str) {
    assert_eq!(
        parsed(&raw("", "", people)),
        Err(BookingErrors {
            people: Some(FieldError::InvalidPeople),
            ..BookingErrors::default()
        })
    );
}

fn customer() -> CustomerId {
    CustomerId(Uuid::from_u128(5))
}

fn draft(customer: Option<CustomerId>, text: RawBooking) -> BookingDraft {
    BookingDraft {
        customer,
        day: date(2026, 6, 1),
        status: BookingStatus::Paid,
        text,
    }
}

#[test]
fn a_valid_draft_becomes_a_booking_with_the_cleaned_texts() {
    let checked = draft(Some(customer()), raw(" Hochzeit ", "", "40")).validate();

    assert_eq!(
        checked,
        Ok(NewBooking {
            customer: customer(),
            day: date(2026, 6, 1),
            status: BookingStatus::Paid,
            details: BookingInfo {
                title: "Hochzeit".to_owned(),
                note: String::new(),
                people: Some(40),
            },
        })
    );
}

#[rstest]
#[case::no_customer(None, "40", true, None)]
#[case::bad_text(Some(customer()), "0", false, Some(FieldError::InvalidPeople))]
#[case::both(None, "0", true, Some(FieldError::InvalidPeople))]
fn a_draft_reports_a_missing_customer_and_bad_texts_at_once(
    #[case] customer: Option<CustomerId>,
    #[case] people: &str,
    #[case] no_customer: bool,
    #[case] people_error: Option<FieldError>,
) {
    assert_eq!(
        draft(customer, raw("", "", people)).validate(),
        Err(BookingErrors {
            customer: no_customer,
            people: people_error,
            ..BookingErrors::default()
        })
    );
}

#[rstest]
#[case::with_people("40", "40")]
#[case::without_people("", "")]
fn a_draft_of_a_booking_holds_all_its_values(#[case] people: &str, #[case] text: &str) {
    let booking = Booking {
        id: BookingId(Uuid::from_u128(9)),
        customer: customer(),
        day: date(2026, 6, 1),
        status: BookingStatus::Paid,
        details: BookingInfo::parse(&raw("Hochzeit", "a\nb", people)).unwrap(),
    };

    assert_eq!(
        BookingDraft::from_booking(&booking),
        draft(Some(customer()), raw("Hochzeit", "a\nb", text))
    );
}

fn range(start: &str, end: &str) -> TimeRange {
    let at = |text: &str| text.parse::<Timestamp>().unwrap();
    TimeRange::new(at(start), at(end)).unwrap()
}

// Berlin is +01:00 in winter and +02:00 in summer. On 2026-03-29 its clock jumps from 02:00 to 03:00, on 2026-10-25
// it goes back from 03:00 to 02:00.
#[rstest]
#[case::to_the_next_week(
    range("2026-06-01T10:00+02:00", "2026-06-01T12:00+02:00"),
    date(2026, 6, 8),
    range("2026-06-08T10:00+02:00", "2026-06-08T12:00+02:00")
)]
#[case::back_over_a_year_end(
    range("2027-01-02T10:00+01:00", "2027-01-02T12:00+01:00"),
    date(2026, 12, 31),
    range("2026-12-31T10:00+01:00", "2026-12-31T12:00+01:00")
)]
#[case::ending_at_midnight(
    range("2026-06-01T22:00+02:00", "2026-06-02T00:00+02:00"),
    date(2026, 6, 8),
    range("2026-06-08T22:00+02:00", "2026-06-09T00:00+02:00")
)]
#[case::off_the_grid(
    range("2026-06-01T10:07:08+02:00", "2026-06-01T10:52:59+02:00"),
    date(2026, 6, 8),
    range("2026-06-08T10:07:08+02:00", "2026-06-08T10:52:59+02:00")
)]
#[case::over_the_zone_change(
    range("2026-03-28T10:00+01:00", "2026-03-28T12:00+01:00"),
    date(2026, 3, 30),
    range("2026-03-30T10:00+02:00", "2026-03-30T12:00+02:00")
)]
#[case::onto_the_23_hour_day(
    range("2026-03-28T00:00+01:00", "2026-03-29T00:00+01:00"),
    date(2026, 3, 29),
    range("2026-03-29T00:00+01:00", "2026-03-30T00:00+02:00")
)]
#[case::off_the_25_hour_day(
    range("2026-10-25T00:00+02:00", "2026-10-26T00:00+01:00"),
    date(2026, 10, 26),
    range("2026-10-26T00:00+01:00", "2026-10-27T00:00+01:00")
)]
// 02:00 happens twice on that day: the earlier one. 03:00 happens once, an hour after the second.
#[case::onto_the_repeated_hour(
    range("2026-10-24T02:00+02:00", "2026-10-24T03:00+02:00"),
    date(2026, 10, 25),
    range("2026-10-25T02:00+02:00", "2026-10-25T03:00+01:00")
)]
// The second 02:15 of the day reads 02:15 like the first.
#[case::off_the_repeated_hour(
    range("2026-10-25T02:15+01:00", "2026-10-25T02:45+01:00"),
    date(2026, 10, 27),
    range("2026-10-27T02:15+01:00", "2026-10-27T02:45+01:00")
)]
// The app makes no such entry, but a stored one keeps its shape.
#[case::ending_after_midnight(
    range("2026-06-01T22:00+02:00", "2026-06-02T01:00+02:00"),
    date(2026, 6, 8),
    range("2026-06-08T22:00+02:00", "2026-06-09T01:00+02:00")
)]
// The last day jiff has an instant of every hour for is the one before 9999-12-31 (its limit is 9999-12-30T22:00Z).
#[case::ending_before_jiffs_limit(
    range("2026-06-01T10:00+02:00", "2026-06-01T12:00+02:00"),
    date(9999, 12, 30),
    range("9999-12-30T10:00+01:00", "9999-12-30T12:00+01:00")
)]
fn a_moved_time_keeps_its_wall_clock_times(#[case] time: TimeRange, #[case] to: Date, #[case] moved: TimeRange) {
    assert_eq!(moved_to_day(&time, to), Some(moved));
}

#[rstest]
#[case::start_in_the_missing_hour(range("2026-03-28T02:15+01:00", "2026-03-28T04:00+01:00"), date(2026, 3, 29))]
#[case::end_in_the_missing_hour(range("2026-03-28T01:00+01:00", "2026-03-28T02:15+01:00"), date(2026, 3, 29))]
#[case::both_in_the_missing_hour(range("2026-03-28T02:15+01:00", "2026-03-28T02:45+01:00"), date(2026, 3, 29))]
// From the first 02:45 to the second 02:15 is half an hour; on another day the end is before the start.
#[case::end_before_the_start(range("2026-10-25T02:45+02:00", "2026-10-25T02:15+01:00"), date(2026, 10, 27))]
#[case::onto_the_last_day(range("2026-06-01T10:00+02:00", "2026-06-01T12:00+02:00"), Date::MAX)]
#[case::to_the_midnight_after_the_last_day(range("2026-06-01T10:00+02:00", "2026-06-02T00:00+02:00"), Date::MAX)]
#[case::onto_the_first_day(range("2026-06-01T00:00+02:00", "2026-06-01T00:15+02:00"), Date::MIN)]
fn a_time_the_day_does_not_have_cannot_be_moved(#[case] time: TimeRange, #[case] to: Date) {
    assert_eq!(moved_to_day(&time, to), None);
}

#[test]
fn moving_jiffs_whole_time_does_not_panic() {
    let all = TimeRange::new(Timestamp::MIN, Timestamp::MAX).unwrap();

    let moved = [Date::MIN, date(2026, 6, 1), Date::MAX].map(|to| moved_to_day(&all, to));

    assert_eq!(moved, [None, None, None]);
}

#[rstest]
#[case::yesterday(date(2026, 5, 31), false)]
#[case::today(date(2026, 6, 1), true)]
#[case::tomorrow(date(2026, 6, 2), true)]
fn bookings_are_upcoming_from_today_on(#[case] day: Date, #[case] upcoming: bool) {
    assert_eq!(is_upcoming(day, date(2026, 6, 1)), upcoming);
}
