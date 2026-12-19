//! Store tests for entry types, entries, the watch and the counts, with a real database.

use super::tests::{START, TODAY, answers, events, raw, start};
use super::*;
use crate::test_support::{name, type_fields};
use jiff::Timestamp;
use oh3_core::{EntryDetails, RawDetails, TypePattern};
use oh3_storage::StorageError;
use rstest::rstest;
use std::sync::mpsc::Receiver;

fn range(start: &str, end: &str) -> TimeRange {
    let at = |text: &str| -> Timestamp { text.parse().unwrap() };
    TimeRange::new(at(start), at(end)).unwrap()
}

/// All of 2026: holds every entry of these tests.
pub(super) fn everything() -> TimeRange {
    range("2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z")
}

/// A day of 2026-03 (UTC midnight to midnight), by its day of month.
fn day(of_march: u8) -> TimeRange {
    let start: Timestamp = format!("2026-03-{of_march:02}T00:00:00Z").parse().unwrap();
    TimeRange::new(start, start + jiff::SignedDuration::from_hours(24)).unwrap()
}

/// An entry of `studio` at `hour` o'clock (UTC) of `of_march`, one hour long, with `title` to tell it apart.
fn new_entry(studio: StudioId, kind: Option<EntryTypeId>, title: &str, of_march: u8, hour: u8) -> NewEntry {
    NewEntry {
        studio,
        kind,
        time: range(
            &format!("2026-03-{of_march:02}T{hour:02}:00:00Z"),
            &format!("2026-03-{of_march:02}T{:02}:00:00Z", hour + 1),
        ),
        link: oh3_core::EntryLink::Standalone(None),
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

fn titles(entries: &[CalendarEntry]) -> Vec<String> {
    entries.iter().map(|entry| entry.details.title().to_owned()).collect()
}

/// The types' names, each with its pattern's key unless it is plain and "person" if it binds one in brackets.
fn type_names(types: &[EntryType]) -> Vec<String> {
    types
        .iter()
        .map(|kind| {
            let pattern = (kind.pattern != TypePattern::Plain).then_some(kind.pattern.key());
            let person = (kind.staffing == oh3_core::StaffingRole::Binds).then_some("person");
            let marks: Vec<&str> = pattern.into_iter().chain(person).collect();
            if marks.is_empty() {
                kind.name.as_str().to_owned()
            } else {
                format!("{} ({})", kind.name.as_str(), marks.join(", "))
            }
        })
        .collect()
}

/// A database with one studio, the five seed types and the entries A (day 30, 08:00, first type), B (day 30, 10:00,
/// first type), C (day 31, 10:00, no type) and D (day 2 of April, no type; outside every `day()` range).
struct Fixture {
    tmp: tempfile::TempDir,
    studio: Studio,
    types: Vec<EntryType>,
    entries: Vec<CalendarEntry>,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studio = db.add_studio(&name("S"), StudioColor::Blue).unwrap();
        let types = db.entry_types().unwrap();
        let first = Some(types[0].id);
        let entries = [
            new_entry(studio.id, first, "A", 30, 8),
            new_entry(studio.id, first, "B", 30, 10),
            new_entry(studio.id, None, "C", 31, 10),
        ]
        .iter()
        .map(|entry| db.add_entry(entry, TODAY).unwrap())
        .collect();
        let later = NewEntry {
            time: range("2026-04-02T10:00:00Z", "2026-04-02T11:00:00Z"),
            ..new_entry(studio.id, None, "D", 30, 8)
        };
        let mut fixture = Fixture {
            tmp,
            studio,
            types,
            entries,
        };
        fixture.entries.push(db.add_entry(&later, TODAY).unwrap());
        fixture
    }

    /// The answer to a watch of [`everything`] while nothing has changed.
    fn all_entries(&self) -> StoreEvent {
        StoreEvent::Entries(calendar(everything()), self.entries.clone())
    }

    /// Starts the worker on the fixture's database and drains the start events.
    fn start(&self) -> (Store, Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, START);
        (store, signals)
    }

    /// Starts the worker, watches `watch` and drains the answer.
    fn start_watching(&self, watch: Watch) -> (Store, Receiver<()>) {
        let (store, signals) = self.start();
        store.send(StoreCommand::Watch(watch));
        events(&store, &signals, 1);
        (store, signals)
    }
}

/// A watch of the calendar range only.
fn calendar(range: TimeRange) -> Watch {
    Watch {
        calendar: Some(range),
        ..Watch::default()
    }
}

/// An event as text: which list it is and the names or titles in it, so that a sequence of them compares at a glance.
fn outline(event: &StoreEvent) -> String {
    let (list, names) = match event {
        StoreEvent::EntryTypes(types) => ("types", type_names(types)),
        StoreEvent::Entries(_, entries) => ("entries", titles(entries)),
        StoreEvent::Bookings(bookings) if bookings.is_empty() => ("bookings", vec![]),
        other => return format!("{other:?}"),
    };
    format!("{list}: {}", names.join(", "))
}

#[rstest]
#[case::add_type(
    |_: &Fixture| StoreCommand::AddType(type_fields("Neu", TypePattern::Dots, true)),
    &["types: Fotoshooting (person), Mietstudio, All-You-Can-Shoot, Blockiert, Event, Neu (dots, person)"],
)]
#[case::update_type(
    |f: &Fixture| StoreCommand::UpdateType(f.types[0].id, type_fields("Shoot", TypePattern::WideStripes, false)),
    &["types: Shoot (wide_stripes), Mietstudio, All-You-Can-Shoot, Blockiert, Event"],
)]
#[case::delete_type(
    |f: &Fixture| StoreCommand::DeleteType(f.types[4].id),
    &["types: Fotoshooting (person), Mietstudio, All-You-Can-Shoot, Blockiert", "entries: A, B, C"],
)]
#[case::reorder_types(
    |f: &Fixture| StoreCommand::ReorderTypes(f.types.iter().rev().map(|kind| kind.id).collect()),
    &["types: Event, Blockiert, All-You-Can-Shoot, Mietstudio, Fotoshooting (person)"],
)]
#[case::update_entry(
    |f: &Fixture| StoreCommand::UpdateEntry(f.entries[0].id, Box::new(new_entry(f.studio.id, None, "A2", 31, 6)), TODAY),
    &["bookings: ", "entries: B, A2, C"],
)]
#[case::delete_entry(
    |f: &Fixture| StoreCommand::DeleteEntry(f.entries[0].id),
    &["bookings: ", "entries: B, C"],
)]
fn each_type_and_entry_command_is_executed_and_only_the_lists_it_changes_sent(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] expected: &[&str],
) {
    let fixture = Fixture::new();
    let watch = calendar(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z"));
    let (store, signals) = fixture.start_watching(watch);

    let received = answers(&store, &signals, command(&fixture));

    let sent: Vec<String> = received.iter().map(outline).collect();
    assert_eq!(sent, expected);
}

#[rstest]
#[case::unknown_type_deleted(
    |_: &Fixture| StoreCommand::DeleteType(EntryTypeId(uuid::Uuid::from_u128(77))),
    StorageError::EntryTypeNotFound { id: EntryTypeId(uuid::Uuid::from_u128(77)) },
    |f: &Fixture| vec![StoreEvent::EntryTypes(f.types.clone()), f.all_entries()],
)]
#[case::duplicate_type_name(
    |_: &Fixture| StoreCommand::AddType(type_fields("event", TypePattern::Plain, false)),
    StorageError::DuplicateTypeName { name: "event".to_owned() },
    |f: &Fixture| vec![StoreEvent::EntryTypes(f.types.clone())],
)]
#[case::unknown_entry_dragged(
    |f: &Fixture| StoreCommand::UpdateEntry(EntryId(uuid::Uuid::from_u128(79)), Box::new(new_entry(f.studio.id, None, "X", 30, 9)), TODAY),
    StorageError::EntryNotFound { id: EntryId(uuid::Uuid::from_u128(79)) },
    |f: &Fixture| vec![StoreEvent::Bookings(vec![]), f.all_entries()],
)]
#[case::unknown_entry_deleted(
    |_: &Fixture| StoreCommand::DeleteEntry(EntryId(uuid::Uuid::from_u128(78))),
    StorageError::EntryNotFound { id: EntryId(uuid::Uuid::from_u128(78)) },
    |f: &Fixture| vec![StoreEvent::Bookings(vec![]), f.all_entries()],
)]
fn a_failing_type_or_entry_command_sends_the_failure_then_its_lists_unchanged(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] error: StorageError,
    #[case] lists: fn(&Fixture) -> Vec<StoreEvent>,
) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(calendar(everything()));

    let received = answers(&store, &signals, command(&fixture));

    let mut expected = vec![StoreEvent::Failed(Failure::new(FailureKind::Save, error))];
    expected.extend(lists(&fixture));
    assert_eq!(received, expected);
}

pub(super) const ATTEMPT: SaveId = SaveId(7);

#[rstest]
#[case::add(
    |f: &Fixture| (None, new_entry(f.studio.id, None, "N", 30, 20)),
    &["A", "B", "N", "C"],
)]
#[case::update(
    |f: &Fixture| (Some(f.entries[0].id), new_entry(f.studio.id, None, "A2", 31, 6)),
    &["B", "A2", "C"],
)]
fn a_saved_entry_is_answered_with_its_attempt_before_the_lists(
    #[case] save: fn(&Fixture) -> (Option<EntryId>, NewEntry),
    #[case] expected_entries: &[&str],
) {
    let fixture = Fixture::new();
    let watch = calendar(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z"));
    let (store, signals) = fixture.start_watching(watch);
    let (editing, entry) = save(&fixture);

    let title = entry.details.title().to_owned();

    let received = answers(
        &store,
        &signals,
        StoreCommand::SaveEntry {
            save: ATTEMPT,
            editing,
            entry: Box::new(entry),
            today: TODAY,
        },
    );

    let [
        StoreEvent::Saved(ATTEMPT, Ok(SavedId::Entry(saved))),
        StoreEvent::Bookings(_),
        StoreEvent::Entries(_, entries),
    ] = received.as_slice()
    else {
        panic!("expected the answer, then bookings and entries, got {received:?}");
    };
    assert_eq!(titles(entries), expected_entries);
    let stored = entries.iter().find(|entry| entry.details.title() == title).unwrap();
    assert_eq!(*saved, stored.id, "the id of the entry saved");
}

#[test]
fn a_save_the_database_refuses_is_answered_as_failed_and_is_no_save_failure_for_the_banner() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(calendar(everything()));
    let gone = EntryId(uuid::Uuid::from_u128(80));

    let received = answers(
        &store,
        &signals,
        StoreCommand::SaveEntry {
            save: ATTEMPT,
            editing: Some(gone),
            entry: Box::new(new_entry(fixture.studio.id, None, "X", 30, 9)),
            today: TODAY,
        },
    );

    let error = StorageError::EntryNotFound { id: gone };
    assert_eq!(
        received,
        vec![
            StoreEvent::Saved(ATTEMPT, Err(Failure::new(FailureKind::Save, error))),
            StoreEvent::Bookings(vec![]),
            fixture.all_entries(),
        ]
    );
}

#[test]
fn a_command_without_a_watched_range_sends_no_entries() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(&store, &signals, StoreCommand::DeleteEntry(fixture.entries[0].id));

    assert_eq!(received, vec![StoreEvent::Bookings(vec![])]);
}

#[rstest]
#[case::only_the_calendar(calendar(day(30)), &["A", "B"])]
#[case::only_the_sheet_day(Watch { calendar: None, sheet_day: Some(day(31)), booking: None, customer: None }, &["C"])]
#[case::both_overlapping_each_entry_once(
    Watch { calendar: Some(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z")), sheet_day: Some(day(30)), booking: None, customer: None },
    &["A", "B", "C"],
)]
#[case::both_disjoint_merged_in_start_order(
    Watch { calendar: Some(day(31)), sheet_day: Some(day(30)), booking: None, customer: None },
    &["A", "B", "C"],
)]
#[case::both_hitting_the_same_entry(
    Watch { calendar: Some(range("2026-03-30T10:30:00Z", "2026-03-30T12:00:00Z")), sheet_day: Some(range("2026-03-30T10:00:00Z", "2026-03-30T10:15:00Z")), booking: None, customer: None },
    &["B"],
)]
fn a_watch_is_answered_with_the_entries_of_its_ranges(#[case] watch: Watch, #[case] expected: &[&str]) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    store.send(StoreCommand::Watch(watch));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Entries(answered, entries)] = events.as_slice() else {
        panic!("expected the entries, got {events:?}");
    };
    assert_eq!(*answered, watch);
    assert_eq!(titles(entries), expected);
}

#[test]
fn an_entry_read_through_both_ranges_arrives_once_whatever_the_read_order() {
    let fixture = Fixture::new();
    let db = Database::open_in(fixture.tmp.path()).unwrap();
    // X and Y start together; ordered by id, X first.
    let mut pair: Vec<CalendarEntry> = ["P", "Q"]
        .iter()
        .map(|title| {
            db.add_entry(&new_entry(fixture.studio.id, None, title, 29, 12), TODAY)
                .unwrap()
        })
        .collect();
    pair.sort_by_key(|entry| entry.id);
    let (x, mut y) = (pair[0].clone(), pair[1].clone());
    // Y now also reaches into the calendar range, which sits after X's end; X does not.
    y.time = range("2026-03-29T12:00:00Z", "2026-03-29T14:00:00Z");
    db.update_entry(
        y.id,
        &NewEntry {
            studio: y.studio,
            kind: y.kind,
            time: y.time,
            link: oh3_core::EntryLink::Standalone(None),
            details: y.details.clone(),
        },
        TODAY,
    )
    .unwrap();
    drop(db);
    let (store, signals) = fixture.start();
    // The calendar range reads only Y, the sheet day X and Y: unsorted, [Y, X, Y].
    let watch = Watch {
        calendar: Some(range("2026-03-29T13:30:00Z", "2026-03-29T14:00:00Z")),
        sheet_day: Some(range("2026-03-29T12:00:00Z", "2026-03-29T12:30:00Z")),
        booking: None,
        customer: None,
    };

    store.send(StoreCommand::Watch(watch));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Entries(_, entries)] = events.as_slice() else {
        panic!("expected the entries, got {events:?}");
    };
    assert_eq!(entries, &[x, y]);
}

#[test]
fn an_empty_watch_is_answered_with_no_entries_without_a_query() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(calendar(everything()));
    // A query would fail without the table.
    raw(&fixture.tmp).execute("DROP TABLE calendar_entries", []).unwrap();

    store.send(StoreCommand::Watch(Watch::default()));

    assert_eq!(
        events(&store, &signals, 1),
        vec![StoreEvent::Entries(Watch::default(), vec![])]
    );
}

#[test]
fn entries_that_cannot_be_read_are_a_load_failure_instead_of_the_entries() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    raw(&fixture.tmp).execute("DROP TABLE calendar_entries", []).unwrap();

    store.send(StoreCommand::Watch(calendar(everything())));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Failed(failure)] = events.as_slice() else {
        panic!("expected one failure, got {events:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(
        failure.detail.contains("no such table: calendar_entries"),
        "{failure:?}"
    );
}

#[test]
fn deleting_a_studio_removes_its_entries_from_the_next_entries() {
    let fixture = Fixture::new();
    let watch = calendar(everything());
    let (store, signals) = fixture.start_watching(watch);

    let received = answers(&store, &signals, StoreCommand::Delete(fixture.studio.id));

    assert_eq!(
        received,
        vec![
            StoreEvent::Studios(vec![]),
            StoreEvent::Bookings(vec![]),
            StoreEvent::Entries(watch, vec![]),
        ]
    );
}

#[test]
fn a_changed_watch_replaces_the_one_later_commands_use() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(calendar(day(30)));
    let second = calendar(day(31));
    store.send(StoreCommand::Watch(second));
    events(&store, &signals, 1);

    let received = answers(&store, &signals, StoreCommand::DeleteEntry(fixture.entries[2].id));

    assert_eq!(received.last(), Some(&StoreEvent::Entries(second, vec![])));
}

#[rstest]
#[case::studio(|f: &Fixture| CountOf::Studio(f.studio.id), 4)]
#[case::type_of_two_entries(|f: &Fixture| CountOf::Type(f.types[0].id), 2)]
#[case::type_without_entries(|f: &Fixture| CountOf::Type(f.types[1].id), 0)]
fn counting_entries_answers_with_the_count(#[case] of: fn(&Fixture) -> CountOf, #[case] expected: u64) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    store.send(StoreCommand::CountEntries(of(&fixture)));

    assert_eq!(
        events(&store, &signals, 1),
        vec![StoreEvent::EntryCount(of(&fixture), expected)]
    );
}

#[test]
fn a_count_that_cannot_be_read_is_a_load_failure() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    raw(&fixture.tmp).execute("DROP TABLE calendar_entries", []).unwrap();

    store.send(StoreCommand::CountEntries(CountOf::Studio(fixture.studio.id)));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Failed(failure)] = events.as_slice() else {
        panic!("expected one failure, got {events:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(
        failure.detail.contains("no such table: calendar_entries"),
        "{failure:?}"
    );
}
