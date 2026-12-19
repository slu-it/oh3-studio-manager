//! Tests of the restore: checking and staging a picked file, and swapping it in.

use std::fs;
use std::path::{Path, PathBuf};

use jiff::ZonedDateTime;
use jiff::civil::date;
use rstest::rstest;
use rusqlite::{Connection, OpenFlags};

use super::{NotRestorable, stage_restore, swap_in};
use crate::backup::name::BackupKind;
use crate::backup::write::{BackupSource, BackupTarget, STAGING_DIR_NAME};
use crate::migrations::{MIGRATIONS, known_version, migrate};
use crate::test_support::add_studio;
use crate::{DATABASE_FILE_NAME, Database, StorageError};

const STAGED: &str = "restore.sqlite3";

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

fn studios_of(path: &Path) -> Vec<String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.prepare("SELECT name FROM studios ORDER BY position")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// A backup written by the app, of a database holding the given studios and `filler` rows in a table of their own,
/// in `<tmp>/elsewhere/backups`.
fn backup_with(tmp: &Path, studios: &[&str], filler: usize) -> PathBuf {
    let data = tmp.join("elsewhere");
    let db = Database::open_in(&data).unwrap();
    for studio in studios {
        add_studio(&db, studio);
    }
    db.connection()
        .execute_batch("CREATE TABLE filler (x TEXT NOT NULL);")
        .unwrap();
    for i in 0..filler {
        db.connection()
            .execute("INSERT INTO filler VALUES (?1)", [format!("{i:0>200}")])
            .unwrap();
    }
    let source = BackupSource::open_in(&data).unwrap();
    let target = BackupTarget::Default(data.join("backups"));
    source.write(&target, BackupKind::Manual, &at()).unwrap().path
}

/// An SQLite file with the schema of the first `n` migrations, in rollback mode.
fn database_at_version(path: &Path, n: usize) {
    let mut conn = Connection::open(path).unwrap();
    migrate(&mut conn, path, &MIGRATIONS[..n]).unwrap();
}

/// A copy of a backup of 600 filler rows in which one leaf page of `filler` (the right-most child of its root) has an
/// invalid page type; page 1 (header, version, schema) and the root are intact, so `quick_check` reports the page.
fn damaged(tmp: &Path, picked: &Path) {
    let backup = backup_with(tmp, &["Nord"], 600);
    let root: i64 = Connection::open_with_flags(&backup, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
        .query_row("SELECT rootpage FROM sqlite_schema WHERE name = 'filler'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let mut bytes = fs::read(&backup).unwrap();
    let page_size = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
    let page_start = |page: usize| (page - 1) * page_size;
    let root = page_start(usize::try_from(root).unwrap());
    // 600 rows of 200 bytes fill many pages, so the root is an interior table page (type 5) with a right-most child.
    assert_eq!(bytes[root], 5);
    let child = u32::from_be_bytes(bytes[root + 8..root + 12].try_into().unwrap());
    let leaf = page_start(usize::try_from(child).unwrap());
    bytes[leaf] = 0xFF;
    fs::write(picked, bytes).unwrap();
}

#[test]
fn a_backup_written_by_the_app_is_staged_with_its_version() {
    let tmp = tempfile::tempdir().unwrap();
    let picked = backup_with(tmp.path(), &["Nord", "Süd"], 0);
    let before = fs::read(&picked).unwrap();
    let data = tmp.path().join("data");

    let staged = stage_restore(&data, &picked).unwrap();

    let staging = data.join(STAGING_DIR_NAME);
    assert_eq!(staged.path(), staging.join(STAGED));
    assert_eq!(staged.version(), known_version(MIGRATIONS));
    assert_eq!(studios_of(staged.path()), ["Nord", "Süd"]);
    assert_eq!(names_in(&staging), [STAGED]);
    assert_eq!(fs::read(&picked).unwrap(), before);
}

// A copy keeps the picked file's mode; a read-only copy would be opened read-only, and a read-only connection that
// closes last leaves the `-wal` and `-shm` it made.
#[cfg(unix)]
#[test]
fn a_read_only_wal_file_is_staged_and_only_the_staged_file_stays() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().join("other-app");
    let db = Database::open_in(&app_data).unwrap();
    add_studio(&db, "Wal");
    // Closing the last connection folds the -wal in and removes it; the file stays in WAL mode.
    drop(db);
    let picked = tmp.path().join("picked.sqlite3");
    fs::copy(app_data.join(DATABASE_FILE_NAME), &picked).unwrap();
    let header = fs::read(&picked).unwrap();
    assert_eq!((header[18], header[19]), (2, 2), "WAL mode");
    fs::set_permissions(&picked, fs::Permissions::from_mode(0o444)).unwrap();
    let data = tmp.path().join("data");

    let staged = stage_restore(&data, &picked).unwrap();

    assert_eq!(studios_of(staged.path()), ["Wal"]);
    assert_eq!(names_in(&data.join(STAGING_DIR_NAME)), [STAGED]);
    assert_eq!(fs::read(&picked).unwrap(), header);
}

#[test]
fn a_file_of_the_oldest_schema_is_staged_with_version_1() {
    let tmp = tempfile::tempdir().unwrap();
    let picked = tmp.path().join("old.sqlite3");
    database_at_version(&picked, 1);
    let data = tmp.path().join("data");

    let staged = stage_restore(&data, &picked).unwrap();

    assert_eq!(staged.version(), 1);
    assert_eq!(names_in(&data.join(STAGING_DIR_NAME)), [STAGED]);
}

/// The inputs that are refused, each built in `tmp` as `picked`.
#[derive(Debug, Clone, Copy)]
enum Refused {
    WalBeside,
    Text,
    ZeroBytes,
    VersionZero,
    TooNew,
    Damaged,
}

fn build(input: Refused, tmp: &Path, picked: &Path) {
    match input {
        Refused::WalBeside => {
            let backup = backup_with(tmp, &["Nord"], 0);
            fs::copy(backup, picked).unwrap();
            let mut wal = picked.as_os_str().to_owned();
            wal.push("-wal");
            fs::write(wal, b"").unwrap();
        }
        Refused::Text => fs::write(picked, "this is not an SQLite database\n".repeat(64)).unwrap(),
        Refused::ZeroBytes => fs::write(picked, b"").unwrap(),
        Refused::VersionZero => Connection::open(picked)
            .unwrap()
            .execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (1);")
            .unwrap(),
        Refused::TooNew => {
            let newer = known_version(MIGRATIONS) + 1;
            Connection::open(picked)
                .unwrap()
                .execute_batch(&format!("CREATE TABLE future (x); PRAGMA user_version = {newer};"))
                .unwrap();
        }
        Refused::Damaged => damaged(tmp, picked),
    }
}

// A 0-byte file is refused as NoSchema: SQLite reads an empty file as an empty database with schema version 0,
// which passes `quick_check`, so only the version tells it apart.
#[rstest]
#[case::wal_beside(Refused::WalBeside)]
#[case::text_file(Refused::Text)]
#[case::zero_bytes(Refused::ZeroBytes)]
#[case::version_zero(Refused::VersionZero)]
#[case::too_new(Refused::TooNew)]
#[case::damaged(Refused::Damaged)]
fn a_refused_file_is_left_as_it_was_and_no_copy_stays(#[case] input: Refused) {
    let tmp = tempfile::tempdir().unwrap();
    let picked = tmp.path().join("picked.sqlite3");
    build(input, tmp.path(), &picked);
    let before = fs::read(&picked).unwrap();
    let data = tmp.path().join("data");

    let err = stage_restore(&data, &picked).unwrap_err();

    let StorageError::NotRestorable { path, reason } = &err else {
        panic!("{err:?}");
    };
    assert_eq!(*path, picked);
    let known = known_version(MIGRATIONS);
    match input {
        Refused::WalBeside => assert_eq!(*reason, NotRestorable::InUse),
        Refused::Text => assert_eq!(*reason, NotRestorable::NotDatabase),
        Refused::ZeroBytes | Refused::VersionZero => assert_eq!(*reason, NotRestorable::NoSchema),
        Refused::TooNew => assert_eq!(
            *reason,
            NotRestorable::TooNew {
                found: known + 1,
                known
            }
        ),
        Refused::Damaged => assert!(
            matches!(reason, NotRestorable::Damaged(text) if text.contains("btreeInitPage() returns error code 11")),
            "{reason:?}"
        ),
    }
    assert_eq!(fs::read(&picked).unwrap(), before);
    let staging = data.join(STAGING_DIR_NAME);
    if staging.exists() {
        assert_eq!(names_in(&staging), Vec::<String>::new());
    }
}

#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_written_names_the_staging_file_and_leaves_the_picked_file() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let picked = backup_with(tmp.path(), &["Nord"], 0);
    let before = fs::read(&picked).unwrap();
    let data = tmp.path().join("data");
    let staging = data.join(STAGING_DIR_NAME);
    fs::create_dir_all(&staging).unwrap();
    // A staging folder without write permission refuses the copy (the tests do not run as root).
    fs::set_permissions(&staging, fs::Permissions::from_mode(0o555)).unwrap();

    let result = stage_restore(&data, &picked);

    fs::set_permissions(&staging, fs::Permissions::from_mode(0o755)).unwrap();
    let err = result.unwrap_err();
    let copy = staging.join("restore-source.sqlite3");
    assert!(
        matches!(&err, StorageError::BackupIo { path, source } if *path == copy
            && source.kind() == std::io::ErrorKind::PermissionDenied),
        "{err:?}"
    );
    assert_eq!(fs::read(&picked).unwrap(), before);
    assert_eq!(names_in(&staging), Vec::<String>::new());
}

/// A live database in `<tmp>/data` holding only the studio "Live", closed; returns the data folder.
fn closed_live(tmp: &Path) -> PathBuf {
    let data = tmp.join("data");
    let db = Database::open_in(&data).unwrap();
    add_studio(&db, "Live");
    drop(db);
    data
}

#[rstest]
#[case::wal("-wal")]
#[case::shm("-shm")]
// A hot journal would be rolled back into the restored file.
#[case::journal("-journal")]
fn a_side_file_beside_the_database_stops_the_swap(#[case] suffix: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let data = closed_live(tmp.path());
    let picked = backup_with(tmp.path(), &["Backup"], 0);
    let staged = stage_restore(&data, &picked).unwrap();
    let staged_path = staged.path().to_path_buf();
    let db_path = data.join(DATABASE_FILE_NAME);
    fs::write(data.join(format!("{DATABASE_FILE_NAME}{suffix}")), b"").unwrap();
    let before = fs::read(&db_path).unwrap();

    let err = swap_in(&data, staged).unwrap_err();

    assert!(
        matches!(&err, StorageError::DatabaseInUse { path } if *path == db_path),
        "{err:?}"
    );
    assert_eq!(fs::read(&db_path).unwrap(), before);
    assert_eq!(studios_of(&staged_path), ["Backup"]);
}

#[test]
fn a_swapped_in_backup_is_what_the_app_opens_next() {
    let tmp = tempfile::tempdir().unwrap();
    let data = closed_live(tmp.path());
    let picked = backup_with(tmp.path(), &["Backup"], 0);
    let staged = stage_restore(&data, &picked).unwrap();
    let staged_path = staged.path().to_path_buf();

    swap_in(&data, staged).unwrap();

    let db = Database::open_in(&data).unwrap();
    let names: Vec<String> = db
        .studios()
        .unwrap()
        .into_iter()
        .map(|s| s.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["Backup"]);
    assert!(!staged_path.exists());
}

#[cfg(unix)]
#[test]
fn a_data_folder_whose_sync_fails_after_the_rename_still_gets_the_restored_file() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let data = closed_live(tmp.path());
    let picked = backup_with(tmp.path(), &["Backup"], 0);
    let staged = stage_restore(&data, &picked).unwrap();
    // Write and search but no read (the tests do not run as root): the rename works, opening the folder to sync it
    // fails.
    fs::set_permissions(&data, fs::Permissions::from_mode(0o300)).unwrap();

    let result = swap_in(&data, staged);

    fs::set_permissions(&data, fs::Permissions::from_mode(0o755)).unwrap();
    result.unwrap();
    let db = Database::open_in(&data).unwrap();
    let names: Vec<String> = db
        .studios()
        .unwrap()
        .into_iter()
        .map(|s| s.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["Backup"]);
}
