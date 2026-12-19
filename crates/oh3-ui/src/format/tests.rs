use super::*;
use jiff::civil::date;
use rstest::rstest;

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.

#[rstest]
#[case::german("de", date(2026, 12, 14), "Montag, 14. Dezember 2026")]
#[case::english("en", date(2026, 12, 14), "Monday 14 December 2026")]
#[case::german_sunday_in_march("de", date(2027, 3, 7), "Sonntag, 7. März 2027")]
#[case::english_sunday_in_march("en", date(2027, 3, 7), "Sunday 7 March 2027")]
fn the_day_is_written_out(#[case] locale: &str, #[case] day: Date, #[case] expected: &str) {
    rust_i18n::set_locale(locale);

    assert_eq!(day_label(day), expected);
}

#[rstest]
#[case::german_one_month("de", date(2026, 12, 14), date(2026, 12, 20), "KW 51 · 14.–20. Dez. 2026")]
#[case::english_one_month("en", date(2026, 12, 14), date(2026, 12, 20), "Week 51 · 14–20 Dec 2026")]
#[case::german_two_months("de", date(2026, 11, 30), date(2026, 12, 6), "KW 49 · 30. Nov. – 6. Dez. 2026")]
#[case::english_two_months("en", date(2026, 11, 30), date(2026, 12, 6), "Week 49 · 30 Nov – 6 Dec 2026")]
#[case::german_two_years("de", date(2026, 12, 28), date(2027, 1, 3), "KW 53 · 28. Dez. – 3. Jan. 2027")]
#[case::english_two_years("en", date(2026, 12, 28), date(2027, 1, 3), "Week 53 · 28 Dec – 3 Jan 2027")]
fn the_week_has_its_iso_number_and_its_days(
    #[case] locale: &str,
    #[case] first: Date,
    #[case] last: Date,
    #[case] expected: &str,
) {
    rust_i18n::set_locale(locale);

    assert_eq!(week_label(first, last), expected);
}

#[rstest]
#[case::german_day("de", CalendarMode::Day, "Mittwoch, 16. Dezember 2026")]
#[case::english_week("en", CalendarMode::Week, "Week 51 · 14–20 Dec 2026")]
#[case::english_month("en", CalendarMode::Month, "December 2026")]
#[case::german_month("de", CalendarMode::Month, "Dezember 2026")]
fn the_range_label_follows_the_mode(#[case] locale: &str, #[case] mode: CalendarMode, #[case] expected: &str) {
    rust_i18n::set_locale(locale);

    assert_eq!(range_label(CalendarView::new(mode, date(2026, 12, 16))), expected);
}

#[rstest]
#[case::german("de", date(2026, 12, 14), "Mo 14.12.")]
#[case::english("en", date(2026, 12, 14), "Mon 14 Dec")]
#[case::german_first_of_june("de", date(2027, 6, 1), "Di 1.6.")]
#[case::english_first_of_june("en", date(2027, 6, 1), "Tue 1 Jun")]
fn the_column_header_is_the_short_day(#[case] locale: &str, #[case] day: Date, #[case] expected: &str) {
    rust_i18n::set_locale(locale);

    assert_eq!(day_header(day), expected);
}

#[rstest]
#[case::german("de", date(2026, 12, 16), "Mi., 16.12.2026")]
#[case::english("en", date(2026, 12, 16), "Wed 16 Dec 2026")]
#[case::german_first_of_june("de", date(2027, 6, 1), "Di., 1.6.2027")]
#[case::english_first_of_june("en", date(2027, 6, 1), "Tue 1 Jun 2027")]
#[case::german_sunday("de", date(2027, 3, 7), "So., 7.3.2027")]
fn a_table_shows_the_day_short(#[case] locale: &str, #[case] day: Date, #[case] expected: &str) {
    rust_i18n::set_locale(locale);

    assert_eq!(table_day(day), expected);
}

#[rstest]
#[case::german("de")]
#[case::english("en")]
fn every_weekday_has_its_long_and_short_name(#[case] locale: &str) {
    rust_i18n::set_locale(locale);
    // 2026-12-14 is a Monday.
    let week: Vec<Date> = (14..=20).map(|day| date(2026, 12, day)).collect();

    let long: Vec<String> = week.iter().map(|day| weekday_long(day.weekday())).collect();
    let short: Vec<String> = week.iter().map(|day| weekday_short(day.weekday())).collect();

    let (expected_long, expected_short) = if locale == "de" {
        (
            [
                "Montag",
                "Dienstag",
                "Mittwoch",
                "Donnerstag",
                "Freitag",
                "Samstag",
                "Sonntag",
            ],
            ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
        )
    } else {
        (
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ],
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        )
    };
    assert_eq!(long, expected_long);
    assert_eq!(short, expected_short);
}

#[rstest]
#[case::german(
    "de",
    [
        "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November",
        "Dezember",
    ],
    ["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."]
)]
#[case::english(
    "en",
    [
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
        "December",
    ],
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
)]
fn every_month_has_its_long_and_short_name(
    #[case] locale: &str,
    #[case] expected_long: [&str; 12],
    #[case] expected_short: [&str; 12],
) {
    rust_i18n::set_locale(locale);

    let long: Vec<String> = (1..=12).map(month_long).collect();
    let short: Vec<String> = (1..=12).map(month_short).collect();

    assert_eq!(long, expected_long);
    assert_eq!(short, expected_short);
}

#[rstest]
#[case(0, "00:00")]
#[case(9, "09:00")]
#[case(23, "23:00")]
fn the_hour_has_two_digits_and_minutes(#[case] hour: u8, #[case] expected: &str) {
    assert_eq!(hour_label(hour), expected);
}

#[rstest]
#[case::morning(600, 720, "10:00–12:00")]
#[case::quarters(555, 1005, "09:15–16:45")]
#[case::to_midnight(1380, 1440, "23:00–24:00")]
#[case::from_midnight(0, 5, "00:00–00:05")]
fn the_time_span_has_an_en_dash(#[case] start: u16, #[case] end: u16, #[case] expected: &str) {
    assert_eq!(time_span(start, end), expected);
}
