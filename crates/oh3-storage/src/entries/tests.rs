//! Tests of the `bookings` table: its schema and the `Database` entry methods.

use jiff::Timestamp;
use oh3_core::{
    CalendarEntry, EntryDetails, EntryId, EntryTypeId, NewEntry, RawDetails, SEED_ENTRY_TYPES, StudioColor, StudioId,
    StudioName, TimeRange,
};
use rstest::rstest;
use rusqlite::types::Value;

use super::ENTRIES_IN;
use crate::{Database, StorageError};

pub(super) fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

pub(super) fn add_studio(db: &Database, text: &str) -> StudioId {
    db.add_studio(&StudioName::parse(text).unwrap(), StudioColor::Blue)
        .unwrap()
        .id
}

/// 2026-03-30 10:00 Berlin (08:00 UTC) in Unix seconds.
const TEN_O_CLOCK: i64 = 1_774_857_600;

/// Inserts an entry row past the app: valid values for every column except the ones `changes` gives (the text
/// columns default to empty).
fn insert_raw(db: &Database, studio: StudioId, changes: &[(&str, Value)]) -> rusqlite::Result<usize> {
    let mut columns: Vec<(&str, Value)> = vec![
        ("id", Value::Blob(EntryId::new().0.as_bytes().to_vec())),
        ("studio_id", Value::Blob(studio.0.as_bytes().to_vec())),
        ("type_id", Value::Null),
        ("starts_at", Value::Integer(TEN_O_CLOCK)),
        ("ends_at", Value::Integer(TEN_O_CLOCK + 3600)),
        ("people", Value::Null),
    ];
    for (name, value) in changes {
        match columns.iter_mut().find(|(column, _)| column == name) {
            Some(column) => column.1 = value.clone(),
            None => columns.push((name, value.clone())),
        }
    }
    let names: Vec<&str> = columns.iter().map(|(name, _)| *name).collect();
    let marks = vec!["?"; columns.len()].join(", ");
    db.connection().execute(
        &format!("INSERT INTO bookings ({}) VALUES ({marks})", names.join(", ")),
        rusqlite::params_from_iter(columns.into_iter().map(|(_, value)| value)),
    )
}

// A table-rebuild migration drops `studios` or `booking_types` while foreign keys are on: ON DELETE CASCADE would
// delete every entry, SET NULL untype them (ADR 0012). Plain references are only checked.
#[test]
fn the_references_of_entries_have_no_actions() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let mut stmt = db
        .connection()
        .prepare(
            "SELECT \"table\", \"from\", \"to\", on_update, on_delete FROM pragma_foreign_key_list('bookings')
             ORDER BY \"from\"",
        )
        .unwrap();
    let references: Vec<(String, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let no_action = |table: &str, from: &str| {
        (
            table.to_owned(),
            from.to_owned(),
            "id".to_owned(),
            "NO ACTION".to_owned(),
            "NO ACTION".to_owned(),
        )
    };
    assert_eq!(
        references,
        [no_action("studios", "studio_id"), no_action("booking_types", "type_id")]
    );
}

#[rstest]
#[case::one_hour(3600)]
#[case::the_longest_day(25 * 3600)]
fn a_row_with_valid_values_is_accepted(#[case] seconds: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let inserted = insert_raw(&db, studio, &[("ends_at", Value::Integer(TEN_O_CLOCK + seconds))]);

    assert_eq!(inserted.map_err(|err| err.to_string()), Ok(1));
}

#[rstest]
#[case::unknown_studio("studio_id", StudioId::new().0.as_bytes().to_vec())]
#[case::unknown_type("type_id", EntryTypeId::new().0.as_bytes().to_vec())]
fn the_table_refuses_references_to_unknown_rows(#[case] column: &str, #[case] unknown: Vec<u8>) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let result = insert_raw(&db, studio, &[(column, Value::Blob(unknown))]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
}

#[rstest]
#[case::id_of_15_bytes("id", Value::Blob(vec![7; 15]))]
#[case::id_text_of_16_chars("id", Value::Text("0123456789abcdef".to_owned()))]
#[case::end_equal_to_start("ends_at", Value::Integer(TEN_O_CLOCK))]
#[case::end_before_start("ends_at", Value::Integer(TEN_O_CLOCK - 1))]
// An entry lies within one Berlin day (ADR 0013), at most 25 hours on the fall-back day.
#[case::longer_than_25_hours("ends_at", Value::Integer(TEN_O_CLOCK + 25 * 3600 + 1))]
#[case::text_start("starts_at", Value::Text("2026-03-30 10:00".to_owned()))]
#[case::text_end("ends_at", Value::Text("2026-03-30 11:00".to_owned()))]
#[case::real_start("starts_at", Value::Real(1.5))]
#[case::no_people("people", Value::Integer(0))]
#[case::too_many_people("people", Value::Integer(1000))]
#[case::people_as_word("people", Value::Text("drei".to_owned()))]
#[case::people_as_fraction("people", Value::Real(2.5))]
fn the_table_refuses_values_outside_the_rules(#[case] column: &str, #[case] value: Value) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let result = insert_raw(&db, studio, &[(column, value)]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

// The column's INTEGER affinity turns a text that is a whole number into an integer before the CHECK runs, so a
// digit text is stored as the number, never as text.
#[test]
fn people_given_as_a_digit_text_are_stored_as_an_integer() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let inserted = insert_raw(&db, studio, &[("people", Value::Text("3".to_owned()))]);

    let stored: rusqlite::Result<(String, i64)> =
        db.connection()
            .query_row("SELECT typeof(people), people FROM bookings", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            });

    assert!(inserted.is_ok(), "{inserted:?}");
    assert_eq!(stored.map_err(|err| err.to_string()), Ok(("integer".to_owned(), 3)));
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn range(start: &str, end: &str) -> TimeRange {
    TimeRange::new(at(start), at(end)).unwrap()
}

/// Every field filled: a multi-line note and the most people.
fn full_details() -> EntryDetails {
    EntryDetails::parse(&RawDetails {
        title: "Hochzeit Müller".to_owned(),
        note: "Erste Zeile\nzweite Zeile".to_owned(),
        customer_name: "Anna Müller".to_owned(),
        customer_phone: "+49 (30) 123-456".to_owned(),
        customer_email: "anna@example.de".to_owned(),
        people: "999".to_owned(),
    })
    .unwrap()
}

pub(super) fn new_entry(studio: StudioId, kind: Option<EntryTypeId>, time: TimeRange) -> NewEntry {
    NewEntry {
        studio,
        kind,
        time,
        details: full_details(),
    }
}

/// The whole of 2026 and a bit, so it holds every entry of these tests.
pub(super) fn everything() -> TimeRange {
    range("2025-12-01T00:00:00Z", "2027-02-01T00:00:00Z")
}

// The DST days: on 2026-03-29 Berlin jumps from 02:00 to 03:00 (01:00 UTC), on 2026-10-25 from 03:00 back to 02:00
// (01:00 UTC). Seconds since the epoch know no wall clock, so these read back as they were stored.
#[rstest]
#[case::ordinary_day("2026-03-30T08:00:00Z", "2026-03-30T10:15:00Z")]
#[case::over_the_spring_forward("2026-03-29T00:30:00Z", "2026-03-29T01:30:00Z")]
#[case::over_the_fall_back("2026-10-25T00:30:00Z", "2026-10-25T01:30:00Z")]
fn an_added_entry_reads_back_with_every_field(#[case] start: &str, #[case] end: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let new = new_entry(studio, Some(SEED_ENTRY_TYPES[2].0), range(start, end));

    let added = db.add_entry(&new).unwrap();

    let expected = CalendarEntry {
        id: added.id,
        studio,
        kind: Some(SEED_ENTRY_TYPES[2].0),
        time: range(start, end),
        details: full_details(),
    };
    assert_eq!(added, expected);
    assert_eq!(added.id.0.get_version_num(), 7);
    assert_eq!(db.entries_in(&everything()).unwrap(), [expected]);
}

#[test]
fn an_entry_without_type_and_details_reads_back_without_them() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let new = NewEntry {
        studio,
        kind: None,
        time: range("2026-03-30T08:00:00Z", "2026-03-30T09:00:00Z"),
        details: EntryDetails::default(),
    };

    let added = db.add_entry(&new).unwrap();

    assert_eq!(db.entries_in(&everything()).unwrap(), [added]);
}

// The later entry is added first, so its id is the smaller one: listing by id would put it first.
#[test]
fn entries_are_listed_by_start() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let later = db
        .add_entry(&new_entry(
            studio,
            None,
            range("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z"),
        ))
        .unwrap();
    let earlier = db
        .add_entry(&new_entry(
            studio,
            None,
            range("2026-03-30T08:00:00Z", "2026-03-30T12:00:00Z"),
        ))
        .unwrap();

    assert_eq!(db.entries_in(&everything()).unwrap(), [earlier, later]);
}

// The entry is 10:00 to 11:00 UTC; ranges are half-open, so one that ends at 10:00 or starts at 11:00 only touches it.
#[rstest]
#[case::ending_at_its_start("2026-03-30T09:00:00Z", "2026-03-30T10:00:00Z", false)]
#[case::starting_at_its_end("2026-03-30T11:00:00Z", "2026-03-30T12:00:00Z", false)]
#[case::taking_its_first_second("2026-03-30T09:00:00Z", "2026-03-30T10:00:01Z", true)]
#[case::taking_its_last_second("2026-03-30T10:59:59Z", "2026-03-30T12:00:00Z", true)]
#[case::inside_it("2026-03-30T10:15:00Z", "2026-03-30T10:30:00Z", true)]
#[case::spanning_it("2026-03-30T00:00:00Z", "2026-03-31T00:00:00Z", true)]
#[case::the_same("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z", true)]
fn entries_in_lists_an_entry_when_the_range_shares_time_with_it(
    #[case] start: &str,
    #[case] end: &str,
    #[case] listed: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let entry = db
        .add_entry(&new_entry(
            studio,
            None,
            range("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z"),
        ))
        .unwrap();

    let found = db.entries_in(&range(start, end)).unwrap();

    let expected = if listed { vec![entry] } else { Vec::new() };
    assert_eq!(found, expected);
}

// An entry lasts up to 25 hours, so one that began up to a day before the range can still reach into it. The range is
// 10:00 to 11:00 UTC; the second entry is the longest there is and takes the range's first second.
#[rstest]
#[case::a_day_before("2026-03-29T10:00:00Z", "2026-03-30T10:30:00Z")]
#[case::the_longest_entry("2026-03-29T09:00:01Z", "2026-03-30T10:00:01Z")]
fn entries_in_lists_an_entry_that_began_a_day_before_the_range(#[case] start: &str, #[case] end: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let entry = db.add_entry(&new_entry(studio, None, range(start, end))).unwrap();

    let found = db
        .entries_in(&range("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z"))
        .unwrap();

    assert_eq!(found, [entry]);
}

// The calendar re-reads its visible range after every change (ADR 0008), so the read must not scan the table, nor the
// whole history before the range: it searches the start index between the range's end and the longest entry
// before its start.
#[test]
fn entries_in_searches_the_start_index() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let mut stmt = db
        .connection()
        .prepare(&format!("EXPLAIN QUERY PLAN {ENTRIES_IN}"))
        .unwrap();
    let plan: Vec<String> = stmt
        .query_map([0, 0, 0], |r| r.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(
        plan,
        ["SEARCH bookings USING INDEX bookings_by_start (starts_at>? AND starts_at<?)"]
    );
}

// Only a file changed outside the app holds such rows; the CHECKs are switched off to write the last three. The read
// spans all of jiff's time, so a start one second before it still lies within the longest entry before the range.
#[rstest]
#[case::invalid_email(&[("customer_email", Value::Text("x".to_owned()))], "customer_email: Some(InvalidEmail)")]
#[case::start_before_the_earliest_time(
    &[("starts_at", Value::Integer(Timestamp::MIN.as_second() - 1))],
    "Unix timestamp seconds"
)]
#[case::end_after_the_latest_time(&[("ends_at", Value::Integer(i64::MAX))], "Unix timestamp seconds")]
#[case::end_not_after_start(&[("ends_at", Value::Integer(TEN_O_CLOCK))], "the end is not after the start")]
fn a_stored_entry_breaking_the_rules_is_an_error_naming_it(
    #[case] changes: &[(&str, Value)],
    #[case] reason_part: &str,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = EntryId::new();
    let mut changes = changes.to_vec();
    changes.push(("id", Value::Blob(id.0.as_bytes().to_vec())));
    insert_raw(&db, studio, &changes).unwrap();

    let result = db.entries_in(&TimeRange::new(Timestamp::MIN, Timestamp::MAX).unwrap());

    assert!(
        matches!(&result, Err(StorageError::InvalidEntry { id: found, reason }) if *found == id && reason.contains(reason_part)),
        "{result:?}"
    );
    let message = result.unwrap_err().to_string();
    assert!(
        message.starts_with(&format!("entry {id} has invalid data in the database: ")),
        "{message}"
    );
}

pub(super) fn ten_to_eleven() -> TimeRange {
    range("2026-03-30T10:00:00Z", "2026-03-30T11:00:00Z")
}

#[test]
fn adding_an_entry_for_an_unknown_studio_fails_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    add_studio(&db, "A");
    let unknown = StudioId::new();

    let result = db.add_entry(&new_entry(unknown, None, ten_to_eleven()));

    assert!(
        matches!(&result, Err(StorageError::StudioNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), []);
}

#[test]
fn adding_an_entry_of_an_unknown_type_fails_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let unknown = EntryTypeId::new();

    let result = db.add_entry(&new_entry(studio, Some(unknown), ten_to_eleven()));

    assert!(
        matches!(&result, Err(StorageError::EntryTypeNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), []);
}

#[test]
fn update_changes_every_field_of_only_that_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b) = (add_studio(&db, "A"), add_studio(&db, "B"));
    let first = db.add_entry(&new_entry(a, None, ten_to_eleven())).unwrap();
    let second = db
        .add_entry(&new_entry(a, Some(SEED_ENTRY_TYPES[0].0), ten_to_eleven()))
        .unwrap();
    let changed = NewEntry {
        studio: b,
        kind: Some(SEED_ENTRY_TYPES[4].0),
        time: range("2026-03-30T07:00:00Z", "2026-03-30T07:15:00Z"),
        details: EntryDetails::parse(&RawDetails {
            title: "Neu".to_owned(),
            people: "1".to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    };

    db.update_entry(second.id, &changed).unwrap();

    let updated = CalendarEntry {
        id: second.id,
        studio: b,
        kind: changed.kind,
        time: changed.time,
        details: changed.details.clone(),
    };
    assert_eq!(db.entries_in(&everything()).unwrap(), [updated, first]);
}

#[test]
fn updating_an_unknown_entry_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let kept = db.add_entry(&new_entry(studio, None, ten_to_eleven())).unwrap();
    let unknown = EntryId::new();

    let result = db.update_entry(unknown, &new_entry(studio, None, ten_to_eleven()));

    assert!(
        matches!(&result, Err(StorageError::EntryNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), [kept]);
}

#[rstest]
#[case::studio(true)]
#[case::kind(false)]
fn updating_an_entry_to_an_unknown_studio_or_type_fails_and_changes_nothing(#[case] unknown_studio: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let kept = db.add_entry(&new_entry(studio, None, ten_to_eleven())).unwrap();
    let (other_studio, other_kind) = (StudioId::new(), EntryTypeId::new());
    let changed = if unknown_studio {
        new_entry(other_studio, None, ten_to_eleven())
    } else {
        new_entry(studio, Some(other_kind), ten_to_eleven())
    };

    let result = db.update_entry(kept.id, &changed);

    let expected = match &result {
        Err(StorageError::StudioNotFound { id }) => unknown_studio && *id == other_studio,
        Err(StorageError::EntryTypeNotFound { id }) => !unknown_studio && *id == other_kind,
        _ => false,
    };
    assert!(expected, "{result:?}");
    assert_eq!(db.entries_in(&everything()).unwrap(), [kept]);
}

#[test]
fn delete_removes_only_that_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let first = db.add_entry(&new_entry(studio, None, ten_to_eleven())).unwrap();
    let second = db.add_entry(&new_entry(studio, None, ten_to_eleven())).unwrap();

    db.delete_entry(first.id).unwrap();

    assert_eq!(db.entries_in(&everything()).unwrap(), [second]);
}

#[test]
fn deleting_an_unknown_entry_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let kept = db.add_entry(&new_entry(studio, None, ten_to_eleven())).unwrap();
    let unknown = EntryId::new();

    let result = db.delete_entry(unknown);

    assert!(
        matches!(&result, Err(StorageError::EntryNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entries_in(&everything()).unwrap(), [kept]);
}

#[test]
fn counts_tell_how_many_entries_a_studio_and_a_type_have() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b) = (add_studio(&db, "A"), add_studio(&db, "B"));
    let (shooting, rental) = (SEED_ENTRY_TYPES[0].0, SEED_ENTRY_TYPES[1].0);
    for (studio, kind) in [(a, Some(shooting)), (a, Some(shooting)), (a, None), (b, Some(rental))] {
        db.add_entry(&new_entry(studio, kind, ten_to_eleven())).unwrap();
    }

    let studios = [a, b, StudioId::new()].map(|id| db.entry_count_for_studio(id).unwrap());
    let types =
        [shooting, rental, SEED_ENTRY_TYPES[2].0, EntryTypeId::new()].map(|id| db.entry_count_for_type(id).unwrap());

    assert_eq!((studios, types), ([3, 1, 0], [2, 1, 0, 0]));
}
