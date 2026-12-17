//! Tests of the `studios` table: its schema, ids and the `Database` studio methods.

use oh3_core::{EntryDetails, MAX_NAME_CHARS, NewEntry, Studio, StudioColor, StudioId, StudioName, TimeRange};
use rstest::rstest;
use rusqlite::types::Value;

use crate::test_support::TODAY;
use crate::{Database, StorageError};

fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

#[test]
fn added_studios_get_uuid_version_7_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added: Vec<Studio> = (0..10).map(|_| add(&db, "A")).collect();

    let versions: Vec<usize> = added.iter().map(|s| s.id.0.get_version_num()).collect();
    assert_eq!(versions, [7; 10]);
}

#[test]
fn ids_of_consecutive_adds_increase() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let ids: Vec<StudioId> = (0..10).map(|_| add(&db, "A").id).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

#[test]
fn a_deleted_studios_id_is_not_given_to_the_next_one() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.add_studio(&StudioName::parse("A").unwrap(), StudioColor::Blue)
        .unwrap();
    let b = db
        .add_studio(&StudioName::parse("B").unwrap(), StudioColor::Blue)
        .unwrap();
    db.delete_studio(b.id).unwrap();

    let c = db
        .add_studio(&StudioName::parse("C").unwrap(), StudioColor::Blue)
        .unwrap();

    assert_ne!(c.id, b.id);
}

#[test]
fn opening_a_new_database_creates_the_studios_table() {
    let tmp = tempfile::tempdir().unwrap();

    let db = open(&tmp);

    let tables: i64 = db
        .connection()
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'studios'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 1);
}

/// Inserts a row with a new valid id, bypassing `add_studio`.
fn insert_raw(db: &Database, name: &str) -> rusqlite::Result<usize> {
    insert_raw_colored(db, name, "blue")
}

/// Like [`insert_raw`], with the colour key given.
fn insert_raw_colored(db: &Database, name: &str, color: &str) -> rusqlite::Result<usize> {
    db.connection().execute(
        "INSERT INTO studios (id, name, color, position) VALUES (?1, ?2, ?3, 0)",
        (StudioId::new().0, name, color),
    )
}

#[rstest]
#[case::ascii("a".repeat(MAX_NAME_CHARS + 1))]
#[case::empty(String::new())]
// SQLite's length() stops counting at a NUL: without its own check, both would pass the length check.
#[case::nul_inside("a\0b".to_owned())]
#[case::nul_before_too_many_chars(format!("x\0{}", "a".repeat(2 * MAX_NAME_CHARS)))]
fn the_table_refuses_names_outside_the_rule(#[case] name: String) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let err = insert_raw(&db, &name).unwrap_err();

    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
}

// SQLite's length() counts characters of TEXT, like chars().count(): 100 two-byte chars are 200 bytes.
#[test]
fn the_table_accepts_the_longest_name_counted_in_chars() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    assert_eq!(insert_raw(&db, &"ä".repeat(MAX_NAME_CHARS)).unwrap(), 1);
}

#[test]
fn ids_are_stored_as_16_byte_blobs() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    add(&db, "A");

    let stored: (i64, String) = db
        .connection()
        .query_row("SELECT length(id), typeof(id) FROM studios", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();

    assert_eq!(stored, (16, "blob".to_owned()));
}

// The id is the primary key and the rows are small, the case SQLite recommends WITHOUT ROWID for.
#[test]
fn the_studios_table_has_no_rowid() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let without_rowid: i64 = db
        .connection()
        .query_row("SELECT wr FROM pragma_table_list WHERE name = 'studios'", [], |r| {
            r.get(0)
        })
        .unwrap();

    assert_eq!(without_rowid, 1);
}

#[rstest]
#[case::blob_of_15_bytes(Value::Blob(vec![7; 15]), "CHECK")]
#[case::blob_of_17_bytes(Value::Blob(vec![7; 17]), "CHECK")]
#[case::text_uuid(Value::Text("0190f5c4-8f5e-7a3b-9c4d-123456789abc".to_owned()), "CHECK")]
// length() counts the characters of a TEXT and the digits of an INTEGER, so these pass a length check alone.
#[case::text_of_16_chars(Value::Text("0123456789abcdef".to_owned()), "CHECK")]
#[case::integer_of_16_digits(Value::Integer(1_234_567_890_123_456), "CHECK")]
// SQLite already refuses NULL in the primary key of a WITHOUT ROWID table (the NOT NULL says it explicitly).
#[case::null(Value::Null, "NOT NULL")]
fn the_table_refuses_ids_that_are_not_16_byte_blobs(#[case] id: Value, #[case] refused_by: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let result = db.connection().execute(
        "INSERT INTO studios (id, name, color, position) VALUES (?1, 'A', 'blue', 0)",
        [id],
    );

    assert!(
        matches!(&result, Err(err) if err.to_string().contains(&format!("{refused_by} constraint failed"))),
        "{result:?}"
    );
}

fn name(text: &str) -> StudioName {
    StudioName::parse(text).unwrap()
}

fn add(db: &Database, text: &str) -> Studio {
    db.add_studio(&name(text), StudioColor::Blue).unwrap()
}

#[test]
fn a_new_database_has_no_studios() {
    let tmp = tempfile::tempdir().unwrap();

    assert_eq!(open(&tmp).studios().unwrap(), []);
}

#[test]
fn added_studios_are_listed_in_the_order_they_were_added() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added = vec![add(&db, "Studio A"), add(&db, "Studio B"), add(&db, "Studio C")];

    assert_eq!(
        added.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["Studio A", "Studio B", "Studio C"]
    );
    assert_eq!(db.studios().unwrap(), added);
}

#[test]
fn an_invalid_stored_name_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    insert_raw(&db, "").unwrap();

    let err = db.studios().unwrap_err();

    assert!(
        matches!(
            err,
            StorageError::InvalidStudioName {
                reason: oh3_core::NameError::Empty,
                ..
            }
        ),
        "{err:?}"
    );
    assert!(err.to_string().ends_with(": the name is empty"), "{err}");
}

// Every 16 bytes are a valid UUID, so only an id of another length or type, written past the CHECK, is unreadable.
#[rstest]
#[case::blob_of_15_bytes(Value::Blob(vec![7; 15]))]
#[case::text_uuid(Value::Text("0190f5c4-8f5e-7a3b-9c4d-123456789abc".to_owned()))]
// An id from a data file made before ADR 0011 (integer ids).
#[case::integer(Value::Integer(1))]
fn an_unreadable_stored_id_is_an_error(#[case] id: Value) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    db.connection()
        .execute(
            "INSERT INTO studios (id, name, color, position) VALUES (?1, 'A', 'blue', 0)",
            [id],
        )
        .unwrap();

    let err = db.studios().unwrap_err();

    assert!(matches!(err, StorageError::Query { .. }), "{err:?}");
}

// Guards the documented listing order: studios on the same position (only possible by writing the file past the app)
// are listed in StudioId order. The `, id` in ORDER BY cannot be observed on its own while the table is WITHOUT
// ROWID: SQLite reads the rows in primary-key order, so they come out in id order without it.
#[test]
fn studios_on_the_same_position_are_listed_by_id() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let mut ids = [StudioId::new(), StudioId::new(), StudioId::new()];
    for id in ids.iter().rev() {
        db.connection()
            .execute(
                "INSERT INTO studios (id, name, color, position) VALUES (?1, 'A', 'blue', 0)",
                [id.0],
            )
            .unwrap();
    }
    ids.sort();

    let listed: Vec<StudioId> = db.studios().unwrap().iter().map(|s| s.id).collect();

    assert_eq!(listed, ids);
}

// A pasted NUL becomes a space in StudioName, so the name passes the table's NUL check.
#[test]
fn a_name_typed_with_a_nul_can_be_added() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added = db.add_studio(&name("\0x"), StudioColor::Blue).unwrap();

    assert_eq!(db.studios().unwrap(), [added]);
}

#[test]
fn update_changes_name_and_colour_of_only_that_studio() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));

    db.update_studio(b.id, &name("Studio B"), StudioColor::Red).unwrap();

    let updated = Studio {
        id: b.id,
        name: name("Studio B"),
        color: StudioColor::Red,
    };
    assert_eq!(db.studios().unwrap(), [a, updated, c]);
}

#[test]
fn updating_an_unknown_studio_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let a = add(&db, "A");
    let unknown = StudioId::new();

    let err = db.update_studio(unknown, &name("X"), StudioColor::Pink).unwrap_err();

    assert!(
        matches!(err, StorageError::StudioNotFound { id } if id == unknown),
        "{err:?}"
    );
    assert_eq!(db.studios().unwrap(), [a]);
}

/// Every colour passes the table's CHECK and reads back as itself; a typo in one of the CHECK's keys fails here.
#[test]
fn an_added_studio_keeps_its_colour_for_every_colour() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let results: Vec<(StudioColor, Result<Studio, StorageError>)> = StudioColor::ALL
        .into_iter()
        .map(|color| (color, db.add_studio(&name(color.key()), color)))
        .collect();

    let refused: Vec<StudioColor> = results.iter().filter(|(_, r)| r.is_err()).map(|(c, _)| *c).collect();
    assert_eq!(refused, [], "colours the table refused");
    let added: Vec<Studio> = results.into_iter().filter_map(|(_, r)| r.ok()).collect();
    let colors: Vec<StudioColor> = added.iter().map(|studio| studio.color).collect();
    assert_eq!(colors, StudioColor::ALL);
    assert_eq!(db.studios().unwrap(), added);
}

#[rstest]
#[case::unknown("grey")]
#[case::capitalised("Blue")]
#[case::empty("")]
fn the_table_refuses_colours_that_are_no_key(#[case] color: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let err = insert_raw_colored(&db, "A", color).unwrap_err();

    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
}

#[test]
fn a_stored_unknown_colour_is_an_error_naming_the_studio_and_the_key() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = StudioId::new();
    db.connection()
        .execute(
            "INSERT INTO studios (id, name, color, position) VALUES (?1, 'A', 'grey', 0)",
            [id.0],
        )
        .unwrap();

    let err = db.studios().unwrap_err();

    assert!(
        matches!(&err, StorageError::InvalidStudioColor { id: found, key } if *found == id && key == "grey"),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        format!("studio {id} has an unknown colour in the database: \"grey\"")
    );
}

#[test]
fn studios_of_a_version_1_database_turn_blue_when_it_is_migrated() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(crate::DATABASE_FILE_NAME);
    let (first, second) = (StudioId::new(), StudioId::new());
    {
        let mut conn = rusqlite::Connection::open(&path).unwrap();
        crate::migrations::migrate(&mut conn, &path, &crate::migrations::MIGRATIONS[..1]).unwrap();
        for (position, (id, text)) in (0_i64..).zip([(first, "Old A"), (second, "Old B")]) {
            conn.execute(
                "INSERT INTO studios (id, name, position) VALUES (?1, ?2, ?3)",
                (id.0, text, position),
            )
            .unwrap();
        }
    }

    let db = Database::open(&path).unwrap();

    let studios = db.studios().unwrap();
    let read: Vec<(StudioId, &str, StudioColor)> = studios.iter().map(|s| (s.id, s.name.as_str(), s.color)).collect();
    assert_eq!(
        read,
        [
            (first, "Old A", StudioColor::Blue),
            (second, "Old B", StudioColor::Blue)
        ]
    );
    let version: u32 = db
        .connection()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, crate::migrations::known_version(crate::migrations::MIGRATIONS));
}

fn positions(db: &Database) -> Vec<i64> {
    let mut stmt = db
        .connection()
        .prepare("SELECT position FROM studios ORDER BY position")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn delete_removes_the_studio_and_keeps_the_others_in_order_with_contiguous_positions() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b, c, d) = (add(&db, "A"), add(&db, "B"), add(&db, "C"), add(&db, "D"));

    db.delete_studio(b.id).unwrap();

    assert_eq!(db.studios().unwrap(), [a, c, d]);
    assert_eq!(positions(&db), [0, 1, 2]);
}

#[test]
fn a_studio_added_after_a_delete_comes_last() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));
    db.delete_studio(a.id).unwrap();

    let d = add(&db, "D");

    assert_eq!(db.studios().unwrap(), [b, c, d]);
}

/// 2026-03-30 08:00 to 09:00 UTC.
fn morning() -> TimeRange {
    TimeRange::new(
        "2026-03-30T08:00:00Z".parse().unwrap(),
        "2026-03-30T09:00:00Z".parse().unwrap(),
    )
    .unwrap()
}

fn add_entry(db: &Database, studio: StudioId) -> oh3_core::CalendarEntry {
    db.add_entry(
        &NewEntry {
            studio,
            kind: None,
            time: morning(),
            link: oh3_core::EntryLink::Standalone(None),
            details: EntryDetails::default(),
        },
        TODAY,
    )
    .unwrap()
}

#[test]
fn deleting_an_unknown_studio_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let a = add(&db, "A");
    let entry = add_entry(&db, a.id);
    let unknown = StudioId::new();

    let err = db.delete_studio(unknown).unwrap_err();

    assert!(
        matches!(err, StorageError::StudioNotFound { id } if id == unknown),
        "{err:?}"
    );
    assert_eq!(db.studios().unwrap(), [a]);
    assert_eq!(db.entries_in(&morning()).unwrap(), [entry]);
}

#[test]
fn deleting_a_studio_deletes_its_entries_and_keeps_the_others() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b) = (add(&db, "A"), add(&db, "B"));
    add_entry(&db, a.id);
    let kept = add_entry(&db, b.id);
    add_entry(&db, a.id);

    let result = db.delete_studio(a.id);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(db.studios().unwrap(), [b]);
    assert_eq!(db.entries_in(&morning()).unwrap(), [kept]);
}

#[test]
fn reorder_sets_the_given_order_with_contiguous_positions_and_it_survives_reopening() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b, c) = (add(&db, "A"), add(&db, "B"), add(&db, "C"));

    db.reorder_studios(&[c.id, a.id, b.id]).unwrap();
    drop(db);

    let db = open(&tmp);
    assert_eq!(db.studios().unwrap(), [c, a, b]);
    assert_eq!(positions(&db), [0, 1, 2]);
}

/// Stands for an id no stored studio has.
const UNKNOWN: usize = usize::MAX;

// Every non-empty case starts with a studio other than the first, so applying it partly would show in the stored
// order; the empty case would write nothing anyway and checks only the error.
#[rstest]
#[case::missing(&[1, 0])]
#[case::none(&[])]
#[case::extra(&[2, 1, 0, UNKNOWN])]
#[case::duplicate_instead_of_one(&[1, 1, 0])]
#[case::duplicate_on_top(&[2, 1, 0, 2])]
#[case::unknown_instead_of_one(&[2, UNKNOWN, 0])]
fn reorder_not_listing_every_studio_once_fails_and_changes_nothing(#[case] indices: &[usize]) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let added = vec![add(&db, "A"), add(&db, "B"), add(&db, "C")];
    let unknown = StudioId::new();
    let order: Vec<StudioId> = indices
        .iter()
        .map(|&i| if i == UNKNOWN { unknown } else { added[i].id })
        .collect();

    let err = db.reorder_studios(&order).unwrap_err();

    assert!(matches!(err, StorageError::ReorderMismatch), "{err:?}");
    assert_eq!(db.studios().unwrap(), added);
}

#[test]
fn two_studios_may_share_a_name() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let (first, second) = (add(&db, "Studio"), add(&db, "Studio"));

    assert_ne!(first.id, second.id);
    assert_eq!(db.studios().unwrap(), [first, second]);
}
