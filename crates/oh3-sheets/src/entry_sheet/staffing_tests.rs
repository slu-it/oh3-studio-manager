//! The staffing warning's lines: which partners the draft has and how each reads.

use super::logic::{partners, staffing_lines};
use super::tests::{DAY, entry, new_draft, quarter};
use crate::Known;
use crate::tests::working;
use jiff::civil::{Date, date};
use oh3_core::{
    BookingId, BookingStatus, CalendarEntry, EntryConflicts, EntryDraft, EntryId, EntryLink, Planning, Quarter,
    StudioColor, TimeRange, TypePattern,
};
use oh3_ui::directory::Directory;
use oh3_ui::test_support::{booked, coloured, kind, type_id};
use rstest::rstest;

/// The app's lists as the staffing warning reads them: studios A and B, type 1 needing a person, type 2 not; one
/// person works, with a break of 15 minutes.
struct World {
    entries: Vec<CalendarEntry>,
    directory: Directory,
    planning: Option<Planning>,
    today: Date,
}

impl World {
    fn new(entries: Vec<CalendarEntry>) -> Self {
        Self {
            entries,
            directory: Directory::default(),
            planning: Some(working(1)),
            today: DAY,
        }
    }

    /// The shown lines of the warning for `draft` (a new entry unless `editing`) with `kept` as the stored time.
    fn lines(&self, editing: Option<EntryId>, draft: &EntryDraft, kept: Option<TimeRange>) -> Vec<String> {
        rust_i18n::set_locale("de");
        let studios = [
            coloured(1, "A", StudioColor::Blue),
            coloured(2, "B", StudioColor::Orange),
        ];
        let mut flagged = kind(1, "Event", TypePattern::Plain);
        flagged.staffing = oh3_core::StaffingRole::Binds;
        let types = [flagged, kind(2, "Frei", TypePattern::Plain)];
        let known = Known {
            studios: &studios,
            entry_types: &types,
            entries: &self.entries,
            directory: &self.directory,
            customer_upcoming: None,
            today: self.today,
            planning: self.planning,
            now: "2026-12-14T12:00:00Z".parse().unwrap(),
        };
        staffing_lines(editing, draft, kept, &known)
            .into_iter()
            .map(|line| {
                assert_eq!(line.shown, line.spoken);
                line.shown
            })
            .collect()
    }
}

/// Entry `n` of studio `studio` with the flagged type, from `start` to `end`, titled `title`.
fn staffed(n: u128, studio: u128, (start, end): (&str, &str), title: &str) -> CalendarEntry {
    CalendarEntry {
        kind: Some(type_id(1)),
        ..entry(n, studio, start, end, title)
    }
}

/// The new entry's draft (12:00 to 13:00 on [`DAY`]) with the type `kind`.
fn draft_of(kind: Option<u128>) -> EntryDraft {
    EntryDraft {
        kind: kind.map(type_id),
        ..new_draft()
    }
}

fn eid(n: u128) -> EntryId {
    EntryId(uuid::Uuid::from_u128(n))
}

#[test]
fn a_flagged_draft_overlapping_a_flagged_entry_gets_its_line() {
    let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);

    let lines = world.lines(None, &draft_of(Some(1)), None);

    assert_eq!(lines, ["Überschneidung: 12:30–13:30 Eins, A"]);
}

#[rstest]
#[case::flagged(Some(1), 1)]
#[case::unflagged(Some(2), 0)]
#[case::untyped(None, 0)]
#[case::unknown_type(Some(9), 0)]
fn only_a_draft_of_a_type_that_needs_a_person_warns(#[case] kind: Option<u128>, #[case] count: usize) {
    let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);

    assert_eq!(world.lines(None, &draft_of(kind), None).len(), count);
}

#[test]
fn nothing_warns_while_the_people_working_are_unknown() {
    let mut world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
    world.planning = None;

    assert_eq!(world.lines(None, &draft_of(Some(1)), None), Vec::<String>::new());
}

#[test]
fn nothing_warns_while_the_draft_time_is_not_valid() {
    let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
    let draft = EntryDraft {
        end: quarter(11, 0),
        ..draft_of(Some(1))
    };

    assert_eq!(world.lines(None, &draft, None), Vec::<String>::new());
}

#[rstest]
#[case::yesterday(date(2026, 12, 15), 0)]
#[case::today(DAY, 1)]
fn a_draft_on_a_day_before_today_does_not_warn(#[case] today: Date, #[case] count: usize) {
    let mut world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
    world.today = today;

    assert_eq!(world.lines(None, &draft_of(Some(1)), None).len(), count);
}

#[rstest]
#[case::new_entry(None, 1)]
#[case::the_edited_entry_itself(Some(10), 0)]
fn the_edited_entry_is_never_its_own_partner(#[case] editing: Option<u128>, #[case] count: usize) {
    let world = World::new(vec![staffed(10, 1, ("12:00", "13:00"), "Eins")]);

    let lines = world.lines(editing.map(eid), &draft_of(Some(1)), None);

    assert_eq!(lines.len(), count, "{lines:?}");
}

#[rstest]
#[case::stored_time_overlaps(("14:00", "15:00"), 1)]
#[case::the_drafts_time_is_not_the_one_kept(("12:00", "13:00"), 0)]
fn a_kept_time_stands_in_for_the_drafts(#[case] partner: (&str, &str), #[case] count: usize) {
    let world = World::new(vec![staffed(11, 1, partner, "Eins")]);
    let kept = entry(10, 1, "14:00", "15:00", "").time;

    let lines = world.lines(Some(eid(10)), &draft_of(Some(1)), Some(kept));

    assert_eq!(lines.len(), count, "{lines:?}");
}

/// An entry kept from 23:00 on `from_day` to `end_hour` the next day (a draft cannot hold a time over midnight) with a
/// flagged partner from 23:30 to 00:30 overlapping it: it warns when its end is after today's midnight; an end at 00:00
/// sharp does not touch today.
#[rstest]
#[case::ending_today(date(2026, 12, 13), 1, 1)]
#[case::ending_at_todays_midnight(date(2026, 12, 13), 0, 0)]
#[case::ending_before_today(date(2026, 12, 12), 1, 0)]
fn a_kept_time_reaching_today_warns_though_the_drafts_day_is_before(
    #[case] from_day: Date,
    #[case] end_hour: u8,
    #[case] count: usize,
) {
    let next = from_day.tomorrow().unwrap();
    let partner = CalendarEntry {
        kind: Some(type_id(1)),
        time: TimeRange::new(
            oh3_core::at(from_day, quarter(23, 30)),
            oh3_core::at(next, quarter(0, 30)),
        )
        .unwrap(),
        ..entry(11, 1, "12:00", "13:00", "Eins")
    };
    let world = World::new(vec![partner]);
    let kept = TimeRange::new(
        oh3_core::at(from_day, quarter(23, 0)),
        oh3_core::at(next, quarter(end_hour, 0)),
    )
    .unwrap();
    let draft = EntryDraft {
        date: from_day,
        start: quarter(23, 0),
        end: quarter(23, 45),
        ..draft_of(Some(1))
    };

    let lines = world.lines(Some(eid(10)), &draft, Some(kept));

    assert_eq!(lines.len(), count, "{lines:?}");
}

#[test]
fn a_partner_of_another_studio_is_named_with_its_studio() {
    let world = World::new(vec![staffed(10, 2, ("12:30", "13:30"), "Zwei")]);

    let lines = world.lines(None, &draft_of(Some(1)), None);

    assert_eq!(lines, ["Überschneidung: 12:30–13:30 Zwei, B"]);
}

#[test]
fn overlaps_come_first_then_the_short_breaks_each_by_start() {
    let world = World::new(vec![
        staffed(13, 1, ("13:00", "14:00"), "Danach"),
        staffed(12, 1, ("12:30", "12:45"), "Spaet"),
        staffed(11, 1, ("12:00", "12:30"), "Frueh"),
        staffed(14, 1, ("11:00", "12:00"), "Davor"),
    ]);

    let lines = world.lines(None, &draft_of(Some(1)), None);

    assert_eq!(
        lines,
        [
            "Überschneidung: 12:00–12:30 Frueh, A",
            "Überschneidung: 12:30–12:45 Spaet, A",
            "Keine 15 Min. Pause: 11:00–12:00 Davor, A",
            "Keine 15 Min. Pause: 13:00–14:00 Danach, A",
        ]
    );
}

#[test]
fn the_short_breaks_are_one_list_by_start_then_id_whichever_side_they_are_on() {
    let entries = [
        staffed(21, 1, ("13:00", "14:00"), "B"),
        staffed(20, 1, ("13:00", "14:00"), "A"),
        staffed(22, 1, ("11:00", "12:00"), "C"),
    ];
    let conflicts = EntryConflicts {
        ends_too_close: vec![eid(21), eid(20)],
        starts_too_close: vec![eid(22)],
        ..EntryConflicts::default()
    };

    let ids: Vec<_> = partners(&conflicts, &entries)
        .iter()
        .map(|(entry, _)| entry.id)
        .collect();

    assert_eq!(ids, [eid(22), eid(20), eid(21)]);
}

/// The quarter `text` ("HH:MM", "24:00" for the end of the day) names.
fn quarter_of(text: &str) -> Quarter {
    if text == "24:00" {
        return Quarter::END_OF_DAY;
    }
    let (hour, minute) = text.split_once(':').unwrap();
    quarter(hour.parse().unwrap(), minute.parse().unwrap())
}

#[rstest]
#[case::the_next_day(
    DAY.tomorrow().unwrap(), ("00:00", "01:00"), ("23:00", "24:00"),
    "Keine 15 Min. Pause: Di 15.12. 00:00–01:00 Fruehstueck, A"
)]
#[case::the_day_before(
    DAY.yesterday().unwrap(), ("23:00", "24:00"), ("00:00", "01:00"),
    "Keine 15 Min. Pause: So 13.12. 23:00–24:00 Fruehstueck, A"
)]
fn a_partner_on_another_day_has_its_date_in_front(
    #[case] day: Date,
    #[case] partner: (&str, &str),
    #[case] draft: (&str, &str),
    #[case] line: &str,
) {
    let mut early = staffed(10, 1, ("12:00", "13:00"), "Fruehstueck");
    early.time = TimeRange::new(
        oh3_core::at(day, quarter_of(partner.0)),
        oh3_core::at(day, quarter_of(partner.1)),
    )
    .unwrap();
    let world = World::new(vec![early]);
    let draft = EntryDraft {
        start: quarter_of(draft.0),
        end: quarter_of(draft.1),
        ..draft_of(Some(1))
    };

    assert_eq!(world.lines(None, &draft, None), [line]);
}

#[test]
fn a_partner_running_over_midnight_shows_its_part_on_the_drafts_day_without_a_date() {
    let mut night = staffed(10, 1, ("23:00", "23:45"), "Nacht");
    night.time = TimeRange::new(
        oh3_core::at(DAY.yesterday().unwrap(), quarter(23, 0)),
        oh3_core::at(DAY, quarter(0, 30)),
    )
    .unwrap();
    let world = World::new(vec![night]);
    let draft = EntryDraft {
        start: quarter(0, 0),
        end: quarter(1, 0),
        ..draft_of(Some(1))
    };

    assert_eq!(
        world.lines(None, &draft, None),
        ["Überschneidung: 00:00–00:30 Nacht, A"]
    );
}

#[test]
fn an_entry_without_a_title_is_named_entry() {
    let world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "")]);

    assert_eq!(
        world.lines(None, &draft_of(Some(1)), None),
        ["Überschneidung: 12:30–13:30 Eintrag, A"]
    );
}

#[rstest]
#[case::cancelled(BookingStatus::Cancelled, 0)]
#[case::requested(BookingStatus::Requested, 1)]
fn an_entry_of_a_cancelled_booking_keeps_nobody_busy(#[case] status: BookingStatus, #[case] count: usize) {
    let mut partner = staffed(10, 1, ("12:30", "13:30"), "Eins");
    partner.link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut world = World::new(vec![partner]);
    world
        .directory
        .replace_bookings(vec![booked(5, 1, DAY, status, "", "")]);

    assert_eq!(world.lines(None, &draft_of(Some(1)), None).len(), count);
}

#[test]
fn a_partner_of_a_studio_not_in_the_list_is_named_with_the_placeholder() {
    // The studio list has no studio 3.
    let world = World::new(vec![staffed(10, 3, ("12:30", "13:30"), "Eins")]);

    let lines = world.lines(None, &draft_of(Some(1)), None);

    assert_eq!(lines, ["Überschneidung: 12:30–13:30 Eins, –"]);
}

#[rstest]
#[case::cancelled(BookingStatus::Cancelled, 0)]
#[case::requested(BookingStatus::Requested, 1)]
fn a_draft_of_a_cancelled_booking_warns_of_nothing(#[case] status: BookingStatus, #[case] count: usize) {
    let mut world = World::new(vec![staffed(10, 1, ("12:30", "13:30"), "Eins")]);
    world
        .directory
        .replace_bookings(vec![booked(5, 1, DAY, status, "", "")]);
    let draft = EntryDraft {
        link: EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5))),
        ..draft_of(Some(1))
    };

    assert_eq!(world.lines(None, &draft, None).len(), count);
}

#[rstest]
#[case::one_partner_is_two_busy_with_two_people(1, 0)]
#[case::two_partners_are_three_busy_with_two_people(2, 2)]
fn the_number_of_people_working_decides_when_it_is_too_many(#[case] partners: u128, #[case] count: usize) {
    let mut world = World::new(
        (1..=partners)
            .map(|n| staffed(n + 10, 1, ("12:30", "13:30"), "Eins"))
            .collect(),
    );
    world.planning = Some(working(2));

    assert_eq!(world.lines(None, &draft_of(Some(1)), None).len(), count);
}

/// Eins (11:00 to 12:00, booking 5) and the new draft from 12:00 to 13:00 in booking `booking`: the same booking's needs
/// no break after Eins, another booking's does.
#[rstest]
#[case::the_same_booking(5, 0)]
#[case::another_booking(6, 1)]
fn a_draft_right_after_an_entry_of_its_booking_does_not_warn(#[case] booking: u128, #[case] count: usize) {
    let mut before = staffed(10, 2, ("11:00", "12:00"), "Eins");
    before.link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut world = World::new(vec![before]);
    world.directory.replace_bookings(vec![
        booked(5, 1, DAY, BookingStatus::Confirmed, "", ""),
        booked(6, 1, DAY, BookingStatus::Confirmed, "", ""),
    ]);
    let draft = EntryDraft {
        link: EntryLink::Booking(BookingId(uuid::Uuid::from_u128(booking))),
        ..draft_of(Some(1))
    };

    assert_eq!(world.lines(None, &draft, None).len(), count);
}

/// Eins (11:00 to 11:45) and the new draft from 12:00: a quarter of an hour apart, a conflict only with a longer break.
#[rstest]
#[case::a_quarter_of_an_hour(15, &[])]
#[case::half_an_hour(30, &["Keine 30 Min. Pause: 11:00–11:45 Eins, B"])]
fn a_draft_warns_within_the_break_the_app_knows(#[case] minutes: u8, #[case] expected: &[&str]) {
    let mut world = World::new(vec![staffed(10, 2, ("11:00", "11:45"), "Eins")]);
    world.planning = Some(Planning {
        break_length: oh3_core::BreakLength::new(minutes).unwrap(),
        ..working(1)
    });

    assert_eq!(world.lines(None, &draft_of(Some(1)), None), expected);
}
