//! The entries of the website's iCalendar files (ADR 0026, amendment "entry types in the subscriptions"): one per
//! calendar entry with its own time and its type's name.

use super::*;

/// The type of the entries that bind a person.
const SHOOTING: u128 = 1;
/// The type of the entries that need somebody free.
const RENTAL: u128 = 2;

fn named_type(n: u128, name: &str, staffing: StaffingRole) -> EntryType {
    EntryType {
        name: TypeName::parse(name).unwrap(),
        ..entry_type(n, staffing)
    }
}

fn named_types() -> Vec<EntryType> {
    vec![
        named_type(SHOOTING, "Fotoshooting", StaffingRole::Binds),
        named_type(RENTAL, "Mietstudio", StaffingRole::NeedsFree),
    ]
}

/// The rows of [`DAY`] for `studios`.
fn on_day(
    entries: &[CalendarEntry],
    statuses: &HashMap<BookingId, BookingStatus>,
    studios: &[StudioId],
) -> Vec<(StudioId, Vec<StudioEntry>)> {
    studio_entries(entries, statuses, &named_types(), studios, DAY, DAY)
}

fn shown(time: TimeRange, kind: Option<&str>) -> StudioEntry {
    StudioEntry {
        time,
        kind: kind.map(|name| TypeName::parse(name).unwrap()),
    }
}

fn both_studios() -> Vec<StudioId> {
    vec![studio(1), studio(2)]
}

#[rstest]
#[case::a_shooting_is_only_in_its_studio(
    &[(SHOOTING, "10:00", "12:00")],
    &[(Some("Fotoshooting"), "10:00", "12:00")]
)]
#[case::overlapping_entries_stay_two(
    &[(SHOOTING, "10:00", "12:00"), (RENTAL, "11:00", "13:00")],
    &[(Some("Fotoshooting"), "10:00", "12:00"), (Some("Mietstudio"), "11:00", "13:00")]
)]
#[case::touching_entries_stay_two(
    &[(SHOOTING, "10:00", "12:00"), (SHOOTING, "12:00", "14:00")],
    &[(Some("Fotoshooting"), "10:00", "12:00"), (Some("Fotoshooting"), "12:00", "14:00")]
)]
#[case::identical_entries_stay_two(
    &[(SHOOTING, "10:00", "12:00"), (SHOOTING, "10:00", "12:00")],
    &[(Some("Fotoshooting"), "10:00", "12:00"), (Some("Fotoshooting"), "10:00", "12:00")]
)]
#[case::no_type(&[(0, "10:00", "12:00")], &[(None, "10:00", "12:00")])]
#[case::over_midnight_is_not_split(
    &[(RENTAL, "22:30", "24:15")],
    &[(Some("Mietstudio"), "22:30", "24:15")]
)]
fn each_entry_is_one_item_with_its_own_time_and_type(
    #[case] entries: &[(u128, &str, &str)],
    #[case] expected: &[(Option<&str>, &str, &str)],
) {
    let entries: Vec<CalendarEntry> = (1..)
        .zip(entries)
        .map(|(n, &(kind, from, until))| entry(n, 1, (kind != 0).then_some(kind), on(DAY, from, until)))
        .collect();

    let rows = on_day(&entries, &HashMap::new(), &both_studios());

    let expected = expected
        .iter()
        .map(|&(kind, from, until)| shown(on(DAY, from, until), kind))
        .collect();
    assert_eq!(rows, [(studio(1), expected), (studio(2), Vec::new())]);
}

#[test]
fn entries_of_requested_and_cancelled_bookings_are_left_out() {
    let entries = [
        of_booking(bound(1, 1, "08:00", "09:00"), 1),
        of_booking(bound(2, 1, "09:00", "10:00"), 2),
        of_booking(bound(3, 1, "10:00", "11:00"), 3),
        bound(4, 1, "11:00", "12:00"),
    ];
    let statuses = HashMap::from([
        (booking(1), BookingStatus::Requested),
        (booking(2), BookingStatus::Cancelled),
        (booking(3), BookingStatus::Confirmed),
    ]);

    let rows = on_day(&entries, &statuses, &[studio(1)]);

    let expected = vec![
        shown(on(DAY, "10:00", "11:00"), Some("Fotoshooting")),
        shown(on(DAY, "11:00", "12:00"), Some("Fotoshooting")),
    ];
    assert_eq!(rows, [(studio(1), expected)]);
}

const PREVIOUS_DAY: Date = date(2026, 5, 31);

#[rstest]
#[case::began_before_and_reaches_in((PREVIOUS_DAY, "22:00"), (DAY, "01:00"), true)]
#[case::ends_exactly_at_the_start((PREVIOUS_DAY, "22:00"), (DAY, "00:00"), false)]
#[case::starts_exactly_at_the_end((NEXT_DAY, "00:00"), (NEXT_DAY, "01:00"), false)]
#[case::runs_past_the_end((DAY, "23:00"), (NEXT_DAY, "01:00"), true)]
fn an_entry_overlapping_the_range_is_shown_uncut(
    #[case] from: (Date, &str),
    #[case] until: (Date, &str),
    #[case] kept: bool,
) {
    let time = TimeRange::new(wall(from.0, from.1), wall(until.0, until.1)).unwrap();

    let rows = on_day(&[entry(1, 1, None, time)], &HashMap::new(), &[studio(1)]);

    let expected = if kept { vec![shown(time, None)] } else { Vec::new() };
    assert_eq!(rows, [(studio(1), expected)]);
}

#[test]
fn the_range_reaches_to_the_end_of_its_last_day() {
    let time = on(NEXT_DAY, "23:00", "23:30");

    let rows = studio_entries(
        &[entry(1, 1, None, time)],
        &HashMap::new(),
        &named_types(),
        &[studio(1)],
        DAY,
        NEXT_DAY,
    );

    assert_eq!(rows, [(studio(1), vec![shown(time, None)])]);
}

#[test]
fn a_type_that_is_not_in_the_list_counts_as_no_type() {
    let time = on(DAY, "10:00", "11:00");

    let rows = on_day(&[entry(1, 1, Some(UNKNOWN), time)], &HashMap::new(), &[studio(1)]);

    assert_eq!(rows, [(studio(1), vec![shown(time, None)])]);
}

#[test]
fn every_listed_studio_has_a_row_in_the_lists_order_and_no_other_one() {
    let entries = [bound(1, 1, "10:00", "11:00"), bound(2, 3, "10:00", "11:00")];

    let rows = on_day(&entries, &HashMap::new(), &[studio(2), studio(1)]);

    let own = vec![shown(on(DAY, "10:00", "11:00"), Some("Fotoshooting"))];
    assert_eq!(rows, [(studio(2), Vec::new()), (studio(1), own)]);
}

#[test]
fn entries_are_ordered_by_start_then_end_then_id() {
    let entries = [
        entry(3, 1, Some(RENTAL), on(DAY, "10:00", "12:00")),
        entry(2, 1, None, on(DAY, "10:00", "11:00")),
        entry(1, 1, Some(SHOOTING), on(DAY, "10:00", "12:00")),
        entry(4, 1, None, on(DAY, "09:00", "14:00")),
    ];

    let rows = on_day(&entries, &HashMap::new(), &[studio(1)]);

    let expected = vec![
        shown(on(DAY, "09:00", "14:00"), None),
        shown(on(DAY, "10:00", "11:00"), None),
        shown(on(DAY, "10:00", "12:00"), Some("Fotoshooting")),
        shown(on(DAY, "10:00", "12:00"), Some("Mietstudio")),
    ];
    assert_eq!(rows, [(studio(1), expected)]);
}
