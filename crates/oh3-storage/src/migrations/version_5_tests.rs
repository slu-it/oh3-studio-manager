//! Migration 5: a file of version 4 keeps its types, in their order, and its entries; `striped` becomes `pattern`.

use oh3_core::SEED_ENTRY_TYPES;
use rstest::rstest;
use rusqlite::types::Value;
use rusqlite::{Connection, params};

use super::version_4_tests::{id, rows};
use super::{MIGRATIONS, current_version, known_version, migrate};
use crate::Database;
use crate::database::DATABASE_FILE_NAME;

/// The user's striped type, after the five seeds.
const CASTING: u128 = 20;
/// The user's plain type, after Casting.
const UMBAU: u128 = 21;

/// 2026-03-30 10:00 Berlin in Unix seconds.
const TEN_O_CLOCK: i64 = 1_774_857_600;

/// A database file as the app of schema version 4 left it: a studio, the seed types (plain), a striped and a plain type
/// of the user's, and an entry of a seed, of each of the user's types and one without a type.
fn version_4_file(tmp: &tempfile::TempDir) -> Connection {
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..4]).unwrap();
    conn.execute(
        "INSERT INTO studios (id, name, color, position) VALUES (?1, 'Loft', 'green', 0)",
        [id(1)],
    )
    .unwrap();
    for (n, name, striped, position) in [(CASTING, "Casting", 1, 5), (UMBAU, "Umbau", 0, 6)] {
        conn.execute(
            "INSERT INTO entry_types (id, name, striped, position) VALUES (?1, ?2, ?3, ?4)",
            params![id(n), name, striped, position],
        )
        .unwrap();
    }
    for (n, kind) in [
        (11, Some(*SEED_ENTRY_TYPES[0].0.0.as_bytes())),
        (12, Some(id(CASTING))),
        (13, Some(id(UMBAU))),
        (14, None),
    ] {
        let start = TEN_O_CLOCK + i64::try_from(n).unwrap() * 3600;
        conn.execute(
            "INSERT INTO calendar_entries (id, studio_id, type_id, starts_at, ends_at, title)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id(n), id(1), kind, start, start + 900, format!("Titel {n}")],
        )
        .unwrap();
    }
    conn
}

const TYPES: &str = "SELECT id, name, position FROM entry_types ORDER BY id";
const ENTRIES: &str = "SELECT * FROM calendar_entries ORDER BY id";

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
fn a_version_4_file_keeps_its_types_and_entries_and_its_striped_type_gets_stripes() {
    let tmp = tempfile::tempdir().unwrap();
    let old = version_4_file(&tmp);
    let (types, entries) = (rows(&old, TYPES).unwrap(), rows(&old, ENTRIES).unwrap());
    drop(old);
    assert_eq!((types.len(), entries.len()), (7, 4));

    let db = Database::open_in(tmp.path()).unwrap();

    let conn = db.connection();
    assert_eq!(rows(conn, TYPES), Ok(types));
    assert_eq!(rows(conn, ENTRIES), Ok(entries));
    let patterns: Vec<Vec<Value>> = [
        ("Fotoshooting", "plain"),
        ("Mietstudio", "plain"),
        ("All-You-Can-Shoot", "plain"),
        ("Blockiert", "plain"),
        ("Event", "plain"),
        ("Casting", "stripes"),
        ("Umbau", "plain"),
    ]
    .iter()
    .map(|(name, pattern)| vec![text(name), text(pattern)])
    .collect();
    assert_eq!(
        rows(conn, "SELECT name, pattern FROM entry_types ORDER BY position"),
        Ok(patterns)
    );
    // `needs_person` since migration 7.
    let columns = ["id", "name", "position", "pattern", "needs_person"].map(|column| vec![text(column)]);
    assert_eq!(
        rows(conn, "SELECT name FROM pragma_table_info('entry_types') ORDER BY cid"),
        Ok(columns.to_vec())
    );
    assert_eq!(rows(conn, "PRAGMA foreign_key_check"), Ok(vec![]));
    assert_eq!(current_version(conn, db.path()).unwrap(), known_version(MIGRATIONS));
}

#[rstest]
#[case::capitalised("Dots")]
#[case::unknown("grey")]
#[case::empty("")]
fn the_table_refuses_patterns_that_are_no_key(#[case] pattern: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let result = db.connection().execute(
        "INSERT INTO entry_types (id, name, position, pattern) VALUES (?1, 'Umbau', 5, ?2)",
        params![id(UMBAU), pattern],
    );

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}
