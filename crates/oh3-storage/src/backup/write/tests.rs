//! Tests of writing a backup: the file, its name, its folder, retention, consistency and cleanup.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use jiff::ZonedDateTime;
use jiff::civil::date;
use rusqlite::{Connection, OpenFlags};

use super::{BackupSource, BackupTarget, STAGING_DIR_NAME, check};
use crate::backup::name::{BackupKind, BackupName};
use crate::test_support::add_studio;
use crate::{DATABASE_FILE_NAME, Database, StorageError};

/// 2026-12-19 14:00:05 Berlin with a sub-second part, as a real clock gives.
fn at() -> ZonedDateTime {
    date(2026, 12, 19)
        .at(14, 0, 5, 123_456_789)
        .in_tz("Europe/Berlin")
        .unwrap()
}

/// A data folder with the app's database holding the studios "Nord" and "Süd"; the database stays open, as in the
/// running app.
fn live() -> (tempfile::TempDir, Database) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    add_studio(&db, "Nord");
    add_studio(&db, "Süd");
    (tmp, db)
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The studio names of a backup file, opened read-only.
fn studios_of(path: &Path) -> Vec<String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.prepare("SELECT name FROM studios ORDER BY position")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn file_name(kind: BackupKind) -> String {
    BackupName::new(&at(), kind).file_name()
}

fn default_target(data: &Path) -> (BackupTarget, PathBuf) {
    let folder = data.join("backups");
    (BackupTarget::Default(folder.clone()), folder)
}

#[test]
fn a_backup_is_one_rollback_file_under_its_name_holding_the_rows() {
    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let written = source.write(&target, BackupKind::Manual, &at()).unwrap();

    let expected = file_name(BackupKind::Manual);
    assert_eq!(expected, "oh3-backup_2026-12-19_14-00-05+0100_manual.sqlite3");
    assert_eq!(written.name.file_name(), expected);
    assert_eq!(written.path, folder.join(&expected));
    assert_eq!(names_in(&folder), vec![expected.clone()]);
    let bytes = fs::read(folder.join(&expected)).unwrap();
    assert_eq!((bytes[18], bytes[19]), (1, 1), "rollback mode");
    assert_eq!(studios_of(&folder.join(&expected)), ["Nord", "Süd"]);
    assert_eq!(names_in(&folder), vec![expected], "reading it left no side file");
    assert_eq!(names_in(&tmp.path().join(STAGING_DIR_NAME)), Vec::<String>::new());
}

#[test]
fn a_second_backup_in_the_same_second_gets_n_2_and_a_third_n_3() {
    let (tmp, db) = live();
    let (target, folder) = default_target(tmp.path());
    let source = BackupSource::open_in(tmp.path()).unwrap();
    let first = source.write(&target, BackupKind::Manual, &at()).unwrap();
    let first_bytes = fs::read(&first.path).unwrap();
    add_studio(&db, "West");

    let second = source.write(&target, BackupKind::Manual, &at()).unwrap();
    let third = source.write(&target, BackupKind::Manual, &at()).unwrap();

    let plain = file_name(BackupKind::Manual);
    let n2 = "oh3-backup_2026-12-19_14-00-05+0100_manual-2.sqlite3";
    let n3 = "oh3-backup_2026-12-19_14-00-05+0100_manual-3.sqlite3";
    assert_eq!(second.name.file_name(), n2);
    assert_eq!(third.name.file_name(), n3);
    assert_eq!(second.path, folder.join(n2));
    let mut expected = vec![plain.clone(), n2.to_owned(), n3.to_owned()];
    expected.sort();
    assert_eq!(names_in(&folder), expected);
    assert_eq!(fs::read(folder.join(&plain)).unwrap(), first_bytes);
    assert_eq!(studios_of(&folder.join(n2)), ["Nord", "Süd", "West"]);
}

#[test]
fn an_interval_backup_prunes_the_oldest_of_thirteen() {
    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    fs::create_dir_all(&folder).unwrap();
    let older: Vec<String> = (1..=12)
        .map(|d| format!("oh3-backup_2026-12-{d:02}_10-00-00+0100_interval.sqlite3"))
        .collect();
    for name in &older {
        fs::write(folder.join(name), b"x").unwrap();
    }
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let written = source.write(&target, BackupKind::Interval, &at()).unwrap();

    let mut expected: Vec<String> = older[1..].to_vec();
    expected.push(file_name(BackupKind::Interval));
    expected.sort();
    assert_eq!(names_in(&folder), expected);
    assert_eq!(written.pruned.deleted, vec![folder.join(&older[0])]);
    assert!(written.pruned.failed.is_empty());
}

#[test]
fn a_writer_holding_its_lock_neither_delays_the_backup_nor_shows_its_uncommitted_rows() {
    let (tmp, db) = live();
    let (target, folder) = default_target(tmp.path());
    let source = BackupSource::open_in(tmp.path()).unwrap();
    let writer = Connection::open(tmp.path().join(DATABASE_FILE_NAME)).unwrap();
    writer
        .execute_batch(
            "BEGIN IMMEDIATE;
             INSERT INTO studios (id, name, position, color) VALUES (randomblob(16), 'Ost', 2, 'red');",
        )
        .unwrap();

    let started = Instant::now();
    let written = source.write(&target, BackupKind::Manual, &at());
    let took = started.elapsed();

    writer.execute_batch("ROLLBACK;").unwrap();
    let written = written.unwrap();
    // Waiting for the writer's lock would take the 5 s busy timeout; the deadline leaves room for a loaded machine.
    assert!(took < Duration::from_secs(2), "the backup waited {took:?}");
    assert_eq!(studios_of(&written.path), ["Nord", "Süd"]);
    assert_eq!(names_in(&folder), vec![file_name(BackupKind::Manual)]);
    drop(db);
}

#[test]
fn a_missing_default_folder_is_created_with_its_parents() {
    let (tmp, _db) = live();
    let folder = tmp.path().join("a").join("b");
    let source = BackupSource::open_in(tmp.path()).unwrap();

    source
        .write(&BackupTarget::Default(folder.clone()), BackupKind::Manual, &at())
        .unwrap();

    assert_eq!(names_in(&folder), vec![file_name(BackupKind::Manual)]);
}

#[test]
fn a_missing_picked_folder_is_refused_and_not_created() {
    let (tmp, _db) = live();
    let folder = tmp.path().join("cloud").join("backups");
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let err = source
        .write(&BackupTarget::Picked(folder.clone()), BackupKind::Manual, &at())
        .unwrap_err();

    assert!(
        matches!(&err, StorageError::BackupFolderMissing { path } if *path == folder),
        "{err:?}"
    );
    assert!(!tmp.path().join("cloud").exists());
}

#[test]
fn a_picked_folder_that_is_a_file_is_refused_and_nothing_is_written() {
    let (tmp, _db) = live();
    let file = tmp.path().join("picked");
    fs::write(&file, b"not a folder").unwrap();
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let err = source
        .write(&BackupTarget::Picked(file.clone()), BackupKind::Manual, &at())
        .unwrap_err();

    assert!(
        matches!(&err, StorageError::BackupFolderMissing { path } if *path == file),
        "{err:?}"
    );
    assert_eq!(fs::read(&file).unwrap(), b"not a folder");
    assert!(
        !tmp.path()
            .join(STAGING_DIR_NAME)
            .join(file_name(BackupKind::Manual))
            .exists()
    );
}

#[cfg(unix)]
#[test]
fn a_folder_that_refuses_the_copy_fails_the_backup_and_leaves_everything_else() {
    use std::os::unix::fs::PermissionsExt;

    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    fs::create_dir_all(&folder).unwrap();
    let existing: Vec<String> = (1..=12)
        .map(|d| format!("oh3-backup_2026-12-{d:02}_10-00-00+0100_interval.sqlite3"))
        .collect();
    for name in &existing {
        fs::write(folder.join(name), b"x").unwrap();
    }
    let source = BackupSource::open_in(tmp.path()).unwrap();
    // A folder without write permission refuses the temp file (the tests do not run as root).
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();

    let result = source.write(&target, BackupKind::Interval, &at());

    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    let err = result.unwrap_err();
    let temp_file = folder.join(BackupName::new(&at(), BackupKind::Interval).temp_name());
    assert!(
        matches!(&err, StorageError::BackupIo { path, .. } if *path == temp_file),
        "{err:?}"
    );
    assert_eq!(names_in(&folder), existing);
    assert_eq!(names_in(&tmp.path().join(STAGING_DIR_NAME)), Vec::<String>::new());
}

#[test]
fn a_leftover_staging_file_of_the_same_name_does_not_stop_the_backup() {
    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    let staging = tmp.path().join(STAGING_DIR_NAME);
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join(file_name(BackupKind::Manual)), b"left by a crash").unwrap();
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let written = source.write(&target, BackupKind::Manual, &at()).unwrap();

    assert_eq!(studios_of(&written.path), ["Nord", "Süd"]);
    assert_eq!(names_in(&folder), vec![file_name(BackupKind::Manual)]);
    assert_eq!(names_in(&staging), Vec::<String>::new());
}

#[test]
fn a_temp_file_older_than_an_hour_goes_and_a_fresh_one_stays() {
    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    fs::create_dir_all(&folder).unwrap();
    let now = SystemTime::try_from(at().timestamp()).unwrap();
    let old = ".oh3-backup_2026-12-19_11-00-00+0100_interval.sqlite3.tmp.nosync";
    let fresh = ".oh3-backup_2026-12-19_13-50-00+0100_interval.sqlite3.tmp.nosync";
    for (name, ago) in [(old, 2 * 3600), (fresh, 600)] {
        let file = fs::File::create(folder.join(name)).unwrap();
        file.set_modified(now - Duration::from_secs(ago)).unwrap();
    }
    let source = BackupSource::open_in(tmp.path()).unwrap();

    source.write(&target, BackupKind::Manual, &at()).unwrap();

    let mut expected = vec![fresh.to_owned(), file_name(BackupKind::Manual)];
    expected.sort();
    assert_eq!(names_in(&folder), expected);
}

#[test]
fn data_version_rises_after_the_app_commits_and_stays_after_a_backup() {
    let (tmp, db) = live();
    let (target, _) = default_target(tmp.path());
    let source = BackupSource::open_in(tmp.path()).unwrap();
    let before = source.data_version().unwrap();

    add_studio(&db, "West");
    let after_commit = source.data_version().unwrap();
    source.write(&target, BackupKind::Manual, &at()).unwrap();
    let after_backup = source.data_version().unwrap();

    assert!(after_commit > before, "{before} -> {after_commit}");
    assert_eq!(after_backup, after_commit);
}

#[test]
fn the_baseline_of_data_version_is_read_when_the_source_opens() {
    let (tmp, db) = live();
    let early = BackupSource::open_in(tmp.path()).unwrap();
    add_studio(&db, "West");
    let late = BackupSource::open_in(tmp.path()).unwrap();

    // Both connections first read the same file; only the early one has a reading from before the commit.
    assert!(
        early.data_version().unwrap() > late.data_version().unwrap(),
        "the early source did not see the commit as a change"
    );
}

// Measured here: with `PRAGMA query_only = ON`, `VACUUM INTO` fails with "attempt to write a readonly database"
// (rusqlite 0.44, bundled SQLite), so the source leaves it off (ADR 0024).
#[test]
fn the_source_leaves_query_only_off_because_it_stops_vacuum_into() {
    let (tmp, _db) = live();
    let (target, _) = default_target(tmp.path());
    let measured = Connection::open(tmp.path().join(DATABASE_FILE_NAME)).unwrap();
    measured.pragma_update(None, "query_only", true).unwrap();
    let copy = tmp.path().join("copy.sqlite3");
    let source = BackupSource::open_in(tmp.path()).unwrap();

    let refused = measured.execute("VACUUM INTO ?1", [copy.to_str().unwrap()]);
    let query_only: i64 = source
        .conn
        .pragma_query_value(None, "query_only", |r| r.get(0))
        .unwrap();
    let written = source.write(&target, BackupKind::Manual, &at()).unwrap();

    assert!(
        matches!(&refused, Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ReadOnly)),
        "{refused:?}"
    );
    assert_eq!(query_only, 0);
    assert_eq!(studios_of(&written.path), ["Nord", "Süd"]);
}

#[test]
fn a_data_folder_without_database_is_refused_and_no_database_is_created() {
    let tmp = tempfile::tempdir().unwrap();

    let err = BackupSource::open_in(tmp.path()).unwrap_err();

    assert!(matches!(err, StorageError::Open { .. }), "{err:?}");
    assert_eq!(names_in(tmp.path()), Vec::<String>::new());
}

#[test]
fn a_staging_file_that_fails_its_check_is_named_with_the_report() {
    let tmp = tempfile::tempdir().unwrap();
    let staging = tmp.path().join("staged.sqlite3");
    fs::write(&staging, "this is not an SQLite database\n".repeat(64)).unwrap();

    let err = check(&staging).unwrap_err();

    assert!(
        matches!(&err, StorageError::BackupCheck { path, detail }
            if *path == staging && detail == "file is not a database"),
        "{err:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_folder_whose_sync_fails_after_the_rename_still_gets_the_backup_and_the_prune() {
    use std::os::unix::fs::PermissionsExt;

    let (tmp, _db) = live();
    let (target, folder) = default_target(tmp.path());
    fs::create_dir_all(&folder).unwrap();
    let source = BackupSource::open_in(tmp.path()).unwrap();
    // Write and search but no read (the tests do not run as root): the copy, the existence check and the rename work,
    // opening the folder to sync it fails, and so does the prune's listing.
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o300)).unwrap();

    let result = source.write(&target, BackupKind::Interval, &at());

    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    let written = result.unwrap();
    assert_eq!(written.path, folder.join(file_name(BackupKind::Interval)));
    assert_eq!(names_in(&folder), [file_name(BackupKind::Interval)]);
    assert_eq!(studios_of(&written.path), ["Nord", "Süd"]);
    let failed: Vec<&PathBuf> = written.pruned.failed.iter().map(|(path, _)| path).collect();
    assert_eq!(failed, [&folder], "the prune ran and could not list the folder");
    assert_eq!(written.pruned.deleted, Vec::<PathBuf>::new());
}

#[test]
fn the_default_backup_folder_is_backups_in_the_data_folder() {
    assert_eq!(
        super::default_backup_dir(Path::new("/data")),
        Path::new("/data/backups")
    );
}
