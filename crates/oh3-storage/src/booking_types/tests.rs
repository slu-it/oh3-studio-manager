//! Tests of the `booking_types` table: its seeds, schema and the `Database` booking type methods.

use oh3_core::{BookingType, BookingTypeId, NameError, SEED_BOOKING_TYPES, StudioColor, StudioId, TypeName};

use crate::migrations::{MIGRATIONS, known_version, migrate};
use crate::{DATABASE_FILE_NAME, Database, StorageError};

fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

/// The seed types as `booking_types()` lists them: in the constant's order, none striped.
fn seeds() -> Vec<BookingType> {
    SEED_BOOKING_TYPES
        .iter()
        .map(|&(id, text)| BookingType {
            id,
            name: TypeName::parse(text).unwrap(),
            striped: false,
        })
        .collect()
}

#[test]
fn a_new_database_has_the_seed_types_in_order_and_none_striped() {
    let tmp = tempfile::tempdir().unwrap();

    assert_eq!(open(&tmp).booking_types().unwrap(), seeds());
}

#[test]
fn a_version_2_database_keeps_its_studios_and_gets_the_seed_types_when_it_is_migrated() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let (first, second) = (StudioId::new(), StudioId::new());
    {
        let mut conn = rusqlite::Connection::open(&path).unwrap();
        migrate(&mut conn, &path, &MIGRATIONS[..2]).unwrap();
        for (position, (id, text, color)) in (0_i64..).zip([(first, "Old A", "red"), (second, "Old B", "pink")]) {
            conn.execute(
                "INSERT INTO studios (id, name, color, position) VALUES (?1, ?2, ?3, ?4)",
                (id.0, text, color, position),
            )
            .unwrap();
        }
    }

    let db = Database::open(&path).unwrap();

    let studios = db.studios().unwrap();
    let read: Vec<(StudioId, &str, StudioColor)> = studios.iter().map(|s| (s.id, s.name.as_str(), s.color)).collect();
    assert_eq!(
        read,
        [(first, "Old A", StudioColor::Red), (second, "Old B", StudioColor::Pink)]
    );
    assert_eq!(db.booking_types().unwrap(), seeds());
    let version: u32 = db
        .connection()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, known_version(MIGRATIONS));
}

#[test]
fn an_invalid_stored_name_is_an_error_naming_the_type() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = BookingTypeId::new();
    db.connection()
        .execute(
            "INSERT INTO booking_types (id, name, position) VALUES (?1, '', 5)",
            [id.0],
        )
        .unwrap();

    let result = db.booking_types();

    assert!(
        matches!(&result, Err(StorageError::InvalidTypeName { id: found, reason: NameError::Empty }) if *found == id),
        "{result:?}"
    );
}
