//! Tests of the `entry_types` table: its seeds, schema and the `Database` entry type methods.

use oh3_core::{
    EntryDetails, EntryType, EntryTypeId, NameError, NewEntry, SEED_ENTRY_TYPES, StaffingRole, StudioColor, StudioName,
    TimeRange, TypeFields, TypeName, TypePattern,
};

use rstest::rstest;

use crate::test_support::TODAY;
use crate::{Database, StorageError};

fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

/// The planning roles of the seed types, in the constant's order: Fotoshooting binds, Blockiert marks, the others need
/// somebody free.
const SEED_ROLES: [StaffingRole; 5] = [
    StaffingRole::Binds,
    StaffingRole::NeedsFree,
    StaffingRole::NeedsFree,
    StaffingRole::Marker,
    StaffingRole::NeedsFree,
];

/// The seed types as `entry_types()` lists them: in the constant's order, all plain, with [`SEED_ROLES`].
fn seeds() -> Vec<EntryType> {
    SEED_ENTRY_TYPES
        .iter()
        .zip(SEED_ROLES)
        .map(|(&(id, text), staffing)| EntryType {
            id,
            name: TypeName::parse(text).unwrap(),
            pattern: TypePattern::Plain,
            staffing,
        })
        .collect()
}

#[test]
fn a_new_database_has_the_seed_types_in_order_all_plain_with_their_planning_roles() {
    let tmp = tempfile::tempdir().unwrap();

    assert_eq!(open(&tmp).entry_types().unwrap(), seeds());
}

#[test]
fn an_invalid_stored_name_is_an_error_naming_the_type() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = EntryTypeId::new();
    db.connection()
        .execute(
            "INSERT INTO entry_types (id, name, position) VALUES (?1, '', 5)",
            [id.0],
        )
        .unwrap();

    let result = db.entry_types();

    assert!(
        matches!(&result, Err(StorageError::InvalidTypeName { id: found, reason: NameError::Empty }) if *found == id),
        "{result:?}"
    );
}

#[test]
fn a_stored_unknown_pattern_is_an_error_naming_the_type_and_the_key() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = EntryTypeId::new();
    db.connection()
        .execute(
            "INSERT INTO entry_types (id, name, pattern, position) VALUES (?1, 'Umbau', 'zigzag', 5)",
            [id.0],
        )
        .unwrap();

    let result = db.entry_types();

    assert!(
        matches!(&result, Err(StorageError::InvalidTypePattern { id: found, key }) if *found == id && key == "zigzag"),
        "{result:?}"
    );
    assert_eq!(
        result.map_err(|err| err.to_string()),
        Err(format!(
            "entry type {id} has an unknown pattern in the database: \"zigzag\""
        ))
    );
}

#[test]
fn a_stored_unknown_planning_role_is_an_error_naming_the_type_and_the_key() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let id = EntryTypeId::new();
    db.connection()
        .execute(
            "INSERT INTO entry_types (id, name, staffing, position) VALUES (?1, 'Umbau', 'unknown', 5)",
            [id.0],
        )
        .unwrap();

    let result = db.entry_types();

    assert!(
        matches!(&result, Err(StorageError::InvalidTypeStaffing { id: found, key }) if *found == id && key == "unknown"),
        "{result:?}"
    );
    assert_eq!(
        result.map_err(|err| err.to_string()),
        Err(format!(
            "entry type {id} has an unknown planning role in the database: \"unknown\""
        ))
    );
}

fn name(text: &str) -> TypeName {
    TypeName::parse(text).unwrap()
}

/// What `add_entry_type` and `update_entry_type` take: `text` as the name, and a type that needs somebody free.
fn fields(text: &str, pattern: TypePattern) -> TypeFields {
    TypeFields {
        name: name(text),
        pattern,
        staffing: StaffingRole::NeedsFree,
    }
}

fn add(db: &Database, text: &str) -> EntryType {
    db.add_entry_type(&fields(text, TypePattern::Plain)).unwrap()
}

#[test]
fn added_types_come_after_the_seeds_with_their_patterns_and_new_uuid_version_7_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added: Vec<EntryType> = TypePattern::ALL
        .iter()
        .map(|&pattern| db.add_entry_type(&fields(pattern.key(), pattern)).unwrap())
        .collect();

    let expected: Vec<(TypeName, TypePattern, usize)> =
        TypePattern::ALL.iter().map(|&p| (name(p.key()), p, 7)).collect();
    let got: Vec<(TypeName, TypePattern, usize)> = added
        .iter()
        .map(|t| (t.name.clone(), t.pattern, t.id.0.get_version_num()))
        .collect();
    assert_eq!(got, expected);
    assert_eq!(db.entry_types().unwrap(), [seeds(), added].concat());
}

#[rstest]
#[case::seed_in_lower_case(None, "event")]
#[case::seed_in_upper_case(None, "EVENT")]
#[case::seed_as_it_is(None, "Event")]
#[case::umlaut_in_upper_case(Some("Ärger"), "ÄRGER")]
fn adding_a_name_that_exists_ignoring_case_fails_and_writes_nothing(#[case] first: Option<&str>, #[case] text: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    if let Some(first) = first {
        add(&db, first);
    }
    let before = db.entry_types().unwrap();

    let result = db.add_entry_type(&fields(text, TypePattern::Stripes));

    assert!(
        matches!(&result, Err(StorageError::DuplicateTypeName { name }) if name == text),
        "{result:?}"
    );
    assert_eq!(db.entry_types().unwrap(), before);
}

#[rstest]
#[case::binding(StaffingRole::Binds)]
#[case::needing_somebody_free(StaffingRole::NeedsFree)]
#[case::marking(StaffingRole::Marker)]
fn an_added_type_keeps_its_planning_role_and_it_survives_reopening(#[case] staffing: StaffingRole) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added = db
        .add_entry_type(&TypeFields {
            staffing,
            ..fields("Kurs", TypePattern::Dots)
        })
        .unwrap();
    drop(db);

    assert_eq!(
        (added.name.as_str(), added.pattern, added.staffing),
        ("Kurs", TypePattern::Dots, staffing)
    );
    assert_eq!(open(&tmp).entry_types().unwrap(), [seeds(), vec![added]].concat());
}

/// The seed type at `index` with another name and pattern, needing somebody free (as [`fields`] stores it).
fn seed_changed(index: usize, text: &str, pattern: TypePattern) -> EntryType {
    EntryType {
        id: SEED_ENTRY_TYPES[index].0,
        name: name(text),
        pattern,
        staffing: StaffingRole::NeedsFree,
    }
}

#[test]
fn update_changes_name_and_pattern_of_only_that_type() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let blocked = SEED_ENTRY_TYPES[3].0;

    // From the seed's Plain through every other pattern and back to Plain: each update changes the stored pattern.
    let mut read = Vec::new();
    for &pattern in TypePattern::ALL.iter().cycle().skip(1).take(TypePattern::ALL.len()) {
        let text = format!("Gesperrt {}", pattern.key());
        db.update_entry_type(blocked, &fields(&text, pattern)).unwrap();
        read.push(db.entry_types().unwrap());
    }

    let expected: Vec<Vec<EntryType>> = TypePattern::ALL
        .iter()
        .cycle()
        .skip(1)
        .take(TypePattern::ALL.len())
        .map(|&pattern| {
            let mut types = seeds();
            types[3] = seed_changed(3, &format!("Gesperrt {}", pattern.key()), pattern);
            types
        })
        .collect();
    assert_eq!(read, expected);
}

// Fotoshooting binds, Blockiert marks and Event needs somebody free: each update gives one of them another role and
// changes only that type.
#[rstest]
#[case::fotoshooting_to_free(0, StaffingRole::NeedsFree)]
#[case::blocked_to_binds(3, StaffingRole::Binds)]
#[case::event_to_binds(4, StaffingRole::Binds)]
#[case::event_to_marker(4, StaffingRole::Marker)]
fn update_sets_the_planning_role_of_the_type(#[case] index: usize, #[case] staffing: StaffingRole) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let seed = &seeds()[index];

    let changed = TypeFields {
        name: seed.name.clone(),
        pattern: seed.pattern,
        staffing,
    };
    db.update_entry_type(seed.id, &changed).unwrap();

    let mut expected = seeds();
    expected[index].staffing = staffing;
    assert_eq!(db.entry_types().unwrap(), expected);
}

#[test]
fn updating_an_unknown_type_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let unknown = EntryTypeId::new();

    let result = db.update_entry_type(unknown, &fields("X", TypePattern::Stripes));

    assert!(
        matches!(&result, Err(StorageError::EntryTypeNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entry_types().unwrap(), seeds());
}

#[rstest]
#[case::same_case("Event")]
#[case::other_case("EVENT")]
fn updating_to_another_types_name_fails_and_changes_nothing(#[case] text: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let result = db.update_entry_type(SEED_ENTRY_TYPES[1].0, &fields(text, TypePattern::Stripes));

    assert!(
        matches!(&result, Err(StorageError::DuplicateTypeName { name }) if name == text),
        "{result:?}"
    );
    assert_eq!(db.entry_types().unwrap(), seeds());
}

#[test]
fn a_type_may_be_renamed_to_its_own_name_in_other_case() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let result = db.update_entry_type(SEED_ENTRY_TYPES[4].0, &fields("EVENT", TypePattern::Plain));

    assert!(result.is_ok(), "{result:?}");
    let mut expected = seeds();
    expected[4] = seed_changed(4, "EVENT", TypePattern::Plain);
    assert_eq!(db.entry_types().unwrap(), expected);
}

fn positions(db: &Database) -> Vec<i64> {
    let mut stmt = db
        .connection()
        .prepare("SELECT position FROM entry_types ORDER BY position")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn delete_removes_the_type_and_keeps_the_others_in_order_with_contiguous_positions() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    db.delete_entry_type(SEED_ENTRY_TYPES[1].0).unwrap();

    let mut expected = seeds();
    expected.remove(1);
    assert_eq!(db.entry_types().unwrap(), expected);
    assert_eq!(positions(&db), [0, 1, 2, 3]);
}

#[test]
fn deleting_an_unknown_type_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let unknown = EntryTypeId::new();

    let result = db.delete_entry_type(unknown);

    assert!(
        matches!(&result, Err(StorageError::EntryTypeNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(db.entry_types().unwrap(), seeds());
}

#[test]
fn reorder_sets_the_given_order_with_contiguous_positions_and_it_survives_reopening() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let added = add(&db, "Kurs");
    let mut types = [seeds(), vec![added]].concat();
    types.rotate_right(2);
    let order: Vec<EntryTypeId> = types.iter().map(|t| t.id).collect();

    db.reorder_entry_types(&order).unwrap();
    drop(db);

    let db = open(&tmp);
    assert_eq!(db.entry_types().unwrap(), types);
    assert_eq!(positions(&db), [0, 1, 2, 3, 4, 5]);
}

/// Stands for an id no stored type has.
const UNKNOWN: usize = usize::MAX;

// Every non-empty case starts with a type other than the first, so applying it partly would show in the stored
// order; the empty case would write nothing anyway and checks only the error.
#[rstest]
#[case::missing(&[1, 0, 2, 3])]
#[case::none(&[])]
#[case::extra(&[4, 3, 2, 1, 0, UNKNOWN])]
#[case::duplicate_instead_of_one(&[1, 1, 0, 2, 3])]
#[case::duplicate_on_top(&[4, 3, 2, 1, 0, 4])]
#[case::unknown_instead_of_one(&[4, 3, 2, UNKNOWN, 0])]
fn reorder_not_listing_every_type_once_fails_and_changes_nothing(#[case] indices: &[usize]) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let unknown = EntryTypeId::new();
    let order: Vec<EntryTypeId> = indices
        .iter()
        .map(|&i| if i == UNKNOWN { unknown } else { SEED_ENTRY_TYPES[i].0 })
        .collect();

    let result = db.reorder_entry_types(&order);

    assert!(matches!(result, Err(StorageError::TypeReorderMismatch)), "{result:?}");
    assert_eq!(db.entry_types().unwrap(), seeds());
}

#[test]
fn deleting_a_type_untypes_only_its_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = db
        .add_studio(&StudioName::parse("A").unwrap(), StudioColor::Blue)
        .unwrap()
        .id;
    let morning = TimeRange::new(
        "2026-03-30T08:00:00Z".parse().unwrap(),
        "2026-03-30T09:00:00Z".parse().unwrap(),
    )
    .unwrap();
    let (rental, event) = (SEED_ENTRY_TYPES[1].0, SEED_ENTRY_TYPES[4].0);
    let entries: Vec<_> = [Some(rental), Some(event), None, Some(rental)]
        .into_iter()
        .map(|kind| {
            db.add_entry(
                &NewEntry {
                    studio,
                    kind,
                    time: morning,
                    link: oh3_core::EntryLink::Standalone(None),
                    details: EntryDetails::default(),
                },
                TODAY,
            )
            .unwrap()
        })
        .collect();

    let result = db.delete_entry_type(rental);

    assert!(result.is_ok(), "{result:?}");
    let mut expected = entries;
    expected[0].kind = None;
    expected[3].kind = None;
    assert_eq!(db.entries_in(&morning).unwrap(), expected);
}
