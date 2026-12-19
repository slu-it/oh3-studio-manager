//! Tests of opening the database with a backup before a migration (ADR 0024).

use std::fs;
use std::path::{Path, PathBuf};

use jiff::ZonedDateTime;
use jiff::civil::date;
use rstest::rstest;
use rusqlite::{Connection, OpenFlags};

use super::{DATABASE_FILE_NAME, Database};
use crate::backup::{BackupKind, BackupName, BackupTarget};
use crate::migrations::{MIGRATIONS, known_version, migrate};
use crate::{STAGING_DIR_NAME, StorageError};

fn at() -> ZonedDateTime {
    date(2026, 12, 19)
        .at(14, 0, 5, 123_456_789)
        .in_tz("Europe/Berlin")
        .unwrap()
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn version_of(path: &Path) -> u32 {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap()
}

fn studios_of(path: &Path) -> Vec<String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.prepare("SELECT name FROM studios ORDER BY position")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// The database file in `<tmp>/data` with the schema of the first `n` migrations and the studio "Alt", in rollback
/// mode and closed; returns the data folder.
fn data_at_version(tmp: &Path, n: u32) -> PathBuf {
    let data = tmp.join("data");
    fs::create_dir_all(&data).unwrap();
    let path = data.join(DATABASE_FILE_NAME);
    let mut conn = Connection::open(&path).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..n as usize]).unwrap();
    conn.execute(
        "INSERT INTO studios (id, name, position, color) VALUES (randomblob(16), 'Alt', 0, 'blue')",
        [],
    )
    .unwrap();
    data
}

/// A picked folder that exists and the default folder in the data folder (not there yet).
fn targets(tmp: &Path, data: &Path) -> (Vec<BackupTarget>, PathBuf, PathBuf) {
    let picked = tmp.join("picked");
    fs::create_dir_all(&picked).unwrap();
    let default = data.join("backups");
    (
        vec![
            BackupTarget::Picked(picked.clone()),
            BackupTarget::Default(default.clone()),
        ],
        picked,
        default,
    )
}

fn pre_update_name() -> String {
    BackupName::new(&at(), BackupKind::PreUpdate).file_name()
}

#[rstest]
#[case::first(1)]
#[case::one_below_known(known_version(MIGRATIONS) - 1)]
fn an_older_file_is_backed_up_at_its_version_before_it_is_migrated(#[case] version: u32) {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_at_version(tmp.path(), version);
    let (targets, picked, default) = targets(tmp.path(), &data);

    let db = Database::open_in_with_backup(&data, &targets, &at()).unwrap();

    let backup = picked.join(pre_update_name());
    assert_eq!(names_in(&picked), [pre_update_name()]);
    assert_eq!(version_of(&backup), version);
    assert_eq!(studios_of(&backup), ["Alt"]);
    assert!(!default.exists());
    assert_eq!(names_in(&data.join(STAGING_DIR_NAME)), Vec::<String>::new());
    drop(db);
    assert_eq!(version_of(&data.join(DATABASE_FILE_NAME)), known_version(MIGRATIONS));
}

#[test]
fn a_missing_picked_folder_hands_the_backup_to_the_next_target() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_at_version(tmp.path(), 1);
    let missing = tmp.path().join("cloud");
    let default = data.join("backups");
    let targets = [
        BackupTarget::Picked(missing.clone()),
        BackupTarget::Default(default.clone()),
    ];

    Database::open_in_with_backup(&data, &targets, &at()).unwrap();

    assert_eq!(names_in(&default), [pre_update_name()]);
    assert_eq!(version_of(&default.join(pre_update_name())), 1);
    assert!(!missing.exists());
}

#[test]
fn when_every_target_fails_the_file_is_neither_migrated_nor_written() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_at_version(tmp.path(), 1);
    let path = data.join(DATABASE_FILE_NAME);
    let before = fs::read(&path).unwrap();
    let missing = tmp.path().join("cloud");
    // A file where the default folder should be: it cannot be created.
    let blocked = data.join("backups");
    fs::write(&blocked, b"a file").unwrap();
    let targets = [
        BackupTarget::Picked(missing.clone()),
        BackupTarget::Default(blocked.clone()),
    ];

    let err = Database::open_in_with_backup(&data, &targets, &at()).unwrap_err();

    let StorageError::PreUpdateBackup { attempts } = &err else {
        panic!("{err:?}");
    };
    let tried: Vec<&PathBuf> = attempts.iter().map(|(path, _)| path).collect();
    assert_eq!(tried, [&missing, &blocked]);
    assert_eq!(
        attempts[0].1,
        StorageError::BackupFolderMissing { path: missing.clone() }.to_string()
    );
    // The default folder's creation failed on the file in its place: EEXIST, 17 on Linux and macOS.
    assert!(
        attempts[1]
            .1
            .starts_with(&format!("backup failed at {}: ", blocked.display()))
            && attempts[1].1.ends_with("(os error 17)"),
        "{attempts:?}"
    );
    assert_eq!(
        err.to_string(),
        format!(
            "no backup before the update could be written, so the database was not updated: {}: {}; {}: {}",
            missing.display(),
            attempts[0].1,
            blocked.display(),
            attempts[1].1
        )
    );
    assert_eq!(version_of(&path), 1);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(names_in(&data), ["backups", DATABASE_FILE_NAME]);
}

#[test]
fn a_current_file_gets_no_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_at_version(tmp.path(), known_version(MIGRATIONS));
    let (targets, picked, default) = targets(tmp.path(), &data);

    Database::open_in_with_backup(&data, &targets, &at()).unwrap();

    assert_eq!(names_in(&picked), Vec::<String>::new());
    assert!(!default.exists());
}

#[rstest]
#[case::no_file(false)]
#[case::empty_file(true)]
fn a_new_file_gets_no_backup_and_is_created(#[case] empty_file_there: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    if empty_file_there {
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join(DATABASE_FILE_NAME), b"").unwrap();
    }
    let (targets, picked, default) = targets(tmp.path(), &data);

    Database::open_in_with_backup(&data, &targets, &at()).unwrap();

    assert_eq!(names_in(&picked), Vec::<String>::new());
    assert!(!default.exists());
    assert_eq!(version_of(&data.join(DATABASE_FILE_NAME)), known_version(MIGRATIONS));
}

#[test]
fn without_any_target_an_older_file_is_not_migrated() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data_at_version(tmp.path(), 1);

    let err = Database::open_in_with_backup(&data, &[], &at()).unwrap_err();

    assert!(
        matches!(&err, StorageError::PreUpdateBackup { attempts } if attempts.is_empty()),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "no backup before the update could be written, so the database was not updated: no backup folder was given"
    );
    assert_eq!(version_of(&data.join(DATABASE_FILE_NAME)), 1);
}
