//! Migration 7: a file of version 6 keeps its entry types; the seed "Fotoshooting" needs a person, found by its id
//! whatever its name, every other type does not; the `planning` table holds one row with one person working (ADR 0018).

use oh3_core::SEED_ENTRY_TYPES;
use rstest::rstest;
use rusqlite::types::Value;
use rusqlite::{Connection, params};

use super::version_4_tests::{id, rows};
use super::{MIGRATIONS, current_version, known_version, migrate};
use crate::Database;
use crate::database::DATABASE_FILE_NAME;

/// A type of the user's, after the five seeds.
const CASTING: u128 = 20;

/// What the version 6 file did with the seed "Fotoshooting".
#[derive(Debug, Clone, Copy)]
enum Fotoshooting {
    Kept,
    /// Renamed to "Shooting" and given dots.
    Renamed,
    Deleted,
}

/// The seed "Fotoshooting"'s id as the table stores it.
fn fotoshooting() -> [u8; 16] {
    *SEED_ENTRY_TYPES[0].0.0.as_bytes()
}

/// A database file as the app of schema version 6 left it: the five seed types, the first changed as `seed` says, and
/// a striped type of the user's.
fn version_6_file(tmp: &tempfile::TempDir, seed: Fotoshooting) -> Connection {
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..6]).unwrap();
    conn.execute(
        "INSERT INTO entry_types (id, name, pattern, position) VALUES (?1, 'Casting', 'stripes', 5)",
        [id(CASTING)],
    )
    .unwrap();
    let change = match seed {
        Fotoshooting::Kept => None,
        Fotoshooting::Renamed => Some("UPDATE entry_types SET name = 'Shooting', pattern = 'dots' WHERE id = ?1"),
        Fotoshooting::Deleted => Some("DELETE FROM entry_types WHERE id = ?1"),
    };
    if let Some(sql) = change {
        assert_eq!(conn.execute(sql, params![fotoshooting()]).unwrap(), 1);
    }
    conn
}

/// Every column of `entry_types` the migration keeps as it is.
const KEPT: &str = "SELECT id, name, pattern, position FROM entry_types ORDER BY id";
/// Each type's name and flag, in the user's order.
const FLAGS: &str = "SELECT name, needs_person FROM entry_types ORDER BY position, id";
const PLANNING: &str = "SELECT * FROM planning";

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn flag(name: &str, needs_person: bool) -> Vec<Value> {
    vec![text(name), Value::Integer(i64::from(needs_person))]
}

#[rstest]
#[case::kept(Fotoshooting::Kept, Some("Fotoshooting"))]
#[case::renamed(Fotoshooting::Renamed, Some("Shooting"))]
#[case::deleted(Fotoshooting::Deleted, None)]
fn only_the_seed_fotoshooting_needs_a_person_whatever_its_name_and_one_person_works(
    #[case] seed: Fotoshooting,
    #[case] first: Option<&str>,
) {
    let tmp = tempfile::tempdir().unwrap();
    let old = version_6_file(&tmp, seed);
    let before = rows(&old, KEPT).unwrap();
    drop(old);

    let db = Database::open_in(tmp.path()).unwrap();

    let conn = db.connection();
    assert_eq!(current_version(conn, db.path()).unwrap(), known_version(MIGRATIONS));
    assert_eq!(rows(conn, KEPT), Ok(before));
    let mut expected: Vec<Vec<Value>> = first.map(|name| flag(name, true)).into_iter().collect();
    expected.extend(["Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event", "Casting"].map(|name| flag(name, false)));
    assert_eq!(rows(conn, FLAGS), Ok(expected));
    assert_eq!(
        rows(conn, PLANNING),
        Ok(vec![vec![Value::Integer(1), Value::Integer(1)]])
    );
}

#[rstest]
#[case::flag_two("UPDATE entry_types SET needs_person = 2")]
#[case::flag_minus_one("UPDATE entry_types SET needs_person = -1")]
#[case::flag_as_word("UPDATE entry_types SET needs_person = 'ja'")]
#[case::flag_null("UPDATE entry_types SET needs_person = NULL")]
#[case::nobody_working("UPDATE planning SET people_working = 0")]
#[case::ten_working("UPDATE planning SET people_working = 10")]
#[case::a_fraction_working("UPDATE planning SET people_working = 2.5")]
#[case::a_word_working("UPDATE planning SET people_working = 'drei'")]
#[case::null_working("UPDATE planning SET people_working = NULL")]
#[case::a_second_row("INSERT INTO planning (id, people_working) VALUES (2, 3)")]
#[case::a_row_without_id("INSERT INTO planning (people_working) VALUES (3)")]
fn the_tables_refuse_a_flag_that_is_no_flag_a_number_outside_one_to_nine_and_a_second_row(#[case] sql: &str) {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_6_file(&tmp, Fotoshooting::Kept));
    let db = Database::open_in(tmp.path()).unwrap();
    let before = [FLAGS, PLANNING].map(|sql| rows(db.connection(), sql));

    let result = db.connection().execute(sql, []);

    let refused = |err: &rusqlite::Error| {
        let text = err.to_string();
        text.contains("CHECK constraint failed") || text.contains("NOT NULL constraint failed")
    };
    assert!(matches!(&result, Err(err) if refused(err)), "{result:?}");
    assert_eq!([FLAGS, PLANNING].map(|sql| rows(db.connection(), sql)), before);
}

// The columns' INTEGER affinity turns a text of digits into its number before the CHECK runs (as for
// `bookings.people`), so such a text is stored as the integer it spells, which the app reads like any other.
#[rstest]
#[case::flag(
    "UPDATE entry_types SET needs_person = '1' WHERE name = 'Event'",
    "SELECT typeof(needs_person), needs_person FROM entry_types WHERE name = 'Event'",
    1
)]
#[case::people_working(
    "UPDATE planning SET people_working = '3'",
    "SELECT typeof(people_working), people_working FROM planning",
    3
)]
fn a_text_of_digits_is_stored_as_the_integer_it_spells(#[case] sql: &str, #[case] read: &str, #[case] stored: i64) {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_6_file(&tmp, Fotoshooting::Kept));
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(db.connection().execute(sql, []).map_err(|err| err.to_string()), Ok(1));

    assert_eq!(
        rows(db.connection(), read),
        Ok(vec![vec![text("integer"), Value::Integer(stored)]])
    );
}
