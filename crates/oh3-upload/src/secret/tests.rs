//! The tests run under nextest, one process per test, so a test may set keyring-core's global default store
//! (`with_store` does) without another test seeing it (`.config/nextest.toml` sets no shared process mode).

use std::os::unix::fs::PermissionsExt;

use keyring_core::{Error, mock};
use rstest::rstest;
use tempfile::TempDir;

use super::*;

const SECRET: &str = "hunter2-secret";

fn password(text: &str) -> Password {
    Password::new(text.to_string())
}

/// A store over a fresh mock keychain; the mock behaves like the real one for set, get and delete (the spike's
/// `keyring-core-check` measured the same answers from gnome-keyring, including `NoEntry` after a delete).
fn keychain(dir: &TempDir) -> SecretStore {
    SecretStore::with_store(dir.path().to_path_buf(), Some(mock::Store::new().unwrap()))
}

fn no_keychain(dir: &TempDir) -> SecretStore {
    SecretStore::with_store(dir.path().to_path_buf(), None)
}

fn file(dir: &TempDir) -> PathBuf {
    dir.path().join(FILE_NAME)
}

/// Makes the mock keychain's next call fail with `error`.
fn inject(error: Error) {
    let entry = Entry::new(SERVICE, ACCOUNT).unwrap();
    entry.as_any().downcast_ref::<mock::Cred>().unwrap().set_error(error);
}

fn platform_error() -> Box<dyn std::error::Error + Send + Sync> {
    Box::new(std::io::Error::other("locked"))
}

fn names(dir: &TempDir) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_saved_password_loads_from_the_keychain() {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    assert_eq!(store.save(&password(SECRET)), Ok(Where::Keychain));
    let (loaded, place) = store.load().unwrap().unwrap();
    assert_eq!((loaded.expose(), place), (SECRET, Where::Keychain));
    assert_eq!(names(&dir), Vec::<String>::new());
}

#[test]
fn a_forgotten_password_is_gone() {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    store.save(&password(SECRET)).unwrap();
    store.forget().unwrap();
    assert!(store.load().unwrap().is_none());
}

#[test]
fn forgetting_nothing_is_fine() {
    let dir = TempDir::new().unwrap();
    assert_eq!(keychain(&dir).forget(), Ok(()));
    assert_eq!(no_keychain(&dir).forget(), Ok(()));
}

#[test]
fn forgetting_removes_the_old_fallback_file_too() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "old").unwrap();
    keychain(&dir).forget().unwrap();
    assert!(!file(&dir).exists());
}

#[test]
fn saving_to_the_keychain_removes_an_old_fallback_file() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "old").unwrap();
    keychain(&dir).save(&password(SECRET)).unwrap();
    assert!(!file(&dir).exists());
}

#[test]
fn a_password_only_in_the_file_loads_as_file_with_a_keychain() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "from-file").unwrap();
    let (loaded, place) = keychain(&dir).load().unwrap().unwrap();
    assert_eq!((loaded.expose(), place), ("from-file", Where::File));
}

#[test]
fn the_keychain_wins_over_the_file() {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    store.save(&password("from-keychain")).unwrap();
    std::fs::write(file(&dir), "from-file").unwrap();
    let (loaded, place) = store.load().unwrap().unwrap();
    assert_eq!((loaded.expose(), place), ("from-keychain", Where::Keychain));
}

#[test]
fn nothing_stored_loads_as_none() {
    let dir = TempDir::new().unwrap();
    assert!(keychain(&dir).load().unwrap().is_none());
}

#[test]
fn a_refused_keychain_on_save_is_an_error_and_writes_no_file() {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    inject(Error::NoStorageAccess(platform_error()));
    let result = store.save(&password(SECRET));
    assert!(matches!(result, Err(SecretError::Keychain { .. })), "{result:?}");
    assert_eq!(names(&dir), Vec::<String>::new());
}

#[test]
fn a_refused_keychain_save_keeps_an_existing_fallback_file() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "old").unwrap();
    let store = keychain(&dir);
    inject(Error::NoStorageAccess(platform_error()));
    let result = store.save(&password(SECRET));
    assert!(matches!(result, Err(SecretError::Keychain { .. })), "{result:?}");
    assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), "old");
}

#[test]
fn a_failing_keychain_on_load_is_an_error() {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    inject(Error::PlatformFailure(platform_error()));
    assert!(matches!(store.load(), Err(SecretError::Keychain { .. })));
}

#[test]
fn a_failing_keychain_on_load_does_not_fall_back_to_the_file() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "from-file").unwrap();
    let store = keychain(&dir);
    inject(Error::NoStorageAccess(platform_error()));
    assert!(store.load().is_err());
}

#[test]
fn a_failing_keychain_on_forget_is_an_error_and_keeps_the_file() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "from-file").unwrap();
    let store = keychain(&dir);
    inject(Error::NoStorageAccess(platform_error()));
    assert!(matches!(store.forget(), Err(SecretError::Keychain { .. })));
    assert!(file(&dir).exists());
}

#[test]
fn without_a_keychain_the_place_is_the_file() {
    let dir = TempDir::new().unwrap();
    assert_eq!(no_keychain(&dir).place(), Where::File);
    assert_eq!(keychain(&dir).place(), Where::Keychain);
}

#[test]
fn the_file_is_written_with_mode_0600() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    assert_eq!(store.save(&password(SECRET)), Ok(Where::File));
    let mode = std::fs::metadata(file(&dir)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), SECRET);
}

#[test]
fn the_file_password_loads_as_file() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    store.save(&password(SECRET)).unwrap();
    let (loaded, place) = store.load().unwrap().unwrap();
    assert_eq!((loaded.expose(), place), (SECRET, Where::File));
}

#[test]
fn a_second_save_replaces_the_file_and_leaves_no_temp_file() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    store.save(&password("first")).unwrap();
    store.save(&password("second")).unwrap();
    assert_eq!(std::fs::read_to_string(file(&dir)).unwrap(), "second");
    assert_eq!(names(&dir), vec![FILE_NAME.to_string()]);
}

#[test]
fn a_stale_temp_file_with_wide_permissions_is_not_reused() {
    let dir = TempDir::new().unwrap();
    let temp = dir.path().join(TEMP_NAME);
    std::fs::write(&temp, "stale").unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();
    no_keychain(&dir).save(&password(SECRET)).unwrap();
    let mode = std::fs::metadata(file(&dir)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(names(&dir), vec![FILE_NAME.to_string()]);
}

#[test]
fn forgetting_removes_the_file() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    store.save(&password(SECRET)).unwrap();
    store.forget().unwrap();
    assert_eq!(names(&dir), Vec::<String>::new());
    assert!(store.load().unwrap().is_none());
}

#[test]
fn a_failed_rename_removes_its_temp_file() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    // A folder in the file's place: the rename fails after the temp file was written.
    std::fs::create_dir(file(&dir)).unwrap();
    let result = store.save(&password(SECRET));
    assert!(matches!(result, Err(SecretError::File { .. })), "{result:?}");
    assert_eq!(names(&dir), vec![FILE_NAME.to_string()]);
}

#[test]
fn saving_into_a_missing_folder_is_a_file_error() {
    let dir = TempDir::new().unwrap();
    let store = SecretStore::with_store(dir.path().join("missing"), None);
    let error = store.save(&password(SECRET)).unwrap_err();
    assert!(
        matches!(&error, SecretError::File { path, .. } if path.ends_with(TEMP_NAME)),
        "{error:?}"
    );
}

#[test]
fn a_file_of_1024_bytes_loads() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "a".repeat(1024)).unwrap();
    let (loaded, _) = no_keychain(&dir).load().unwrap().unwrap();
    assert_eq!(loaded.expose().len(), 1024);
}

#[test]
fn a_file_of_1025_bytes_is_refused() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "a".repeat(1025)).unwrap();
    assert!(matches!(no_keychain(&dir).load(), Err(SecretError::File { .. })));
}

#[test]
fn a_file_that_is_no_utf8_is_refused() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), [0xff, 0xfe, 0x41]).unwrap();
    assert!(matches!(no_keychain(&dir).load(), Err(SecretError::File { .. })));
}

#[test]
fn a_symlink_is_refused_and_not_read_through() {
    let dir = TempDir::new().unwrap();
    let real = dir.path().join("real");
    std::fs::write(&real, SECRET).unwrap();
    std::os::unix::fs::symlink(&real, file(&dir)).unwrap();
    let error = no_keychain(&dir).load().unwrap_err();
    assert!(matches!(error, SecretError::File { .. }));
    assert!(!error.to_string().contains(SECRET));
}

#[test]
fn a_folder_is_refused() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(file(&dir)).unwrap();
    assert!(matches!(no_keychain(&dir).load(), Err(SecretError::File { .. })));
}

#[test]
fn an_empty_file_is_none() {
    let dir = TempDir::new().unwrap();
    std::fs::write(file(&dir), "").unwrap();
    assert!(no_keychain(&dir).load().unwrap().is_none());
}

#[test]
fn the_debug_of_the_store_shows_the_folder_and_place_only() {
    let dir = TempDir::new().unwrap();
    let store = no_keychain(&dir);
    store.save(&password(SECRET)).unwrap();
    let text = format!("{store:?}");
    assert!(!text.contains(SECRET));
    assert!(
        text.contains("File") && text.contains(&dir.path().display().to_string()),
        "{text}"
    );
}

#[rstest]
#[case::bad_encoding(Error::BadEncoding(SECRET.as_bytes().to_vec()))]
#[case::bad_data_format(Error::BadDataFormat(SECRET.as_bytes().to_vec(), platform_error()))]
#[case::invalid(Error::Invalid("password".to_string(), SECRET.to_string()))]
fn a_keychain_error_never_holds_the_password(#[case] error: Error) {
    let dir = TempDir::new().unwrap();
    let store = keychain(&dir);
    inject(error);
    let error = store.load().unwrap_err();
    assert!(matches!(error, SecretError::Keychain { .. }));
    assert!(!format!("{error} {error:?}").contains(SECRET), "{error:?}");
}

#[rstest]
#[case::bad_encoding(Error::BadEncoding(vec![1]), "the stored value is not valid UTF-8")]
#[case::bad_data_format(Error::BadDataFormat(vec![1], platform_error()), "the stored value is malformed")]
#[case::invalid(Error::Invalid("password".to_string(), "x".to_string()), "the value of 'password' is invalid")]
#[case::ambiguous(Error::Ambiguous(Vec::new()), "more than one matching keychain item")]
#[case::locked(Error::NoStorageAccess(platform_error()), "Couldn't access platform storage: locked")]
fn the_keychain_error_text_says_what_failed(#[case] error: Error, #[case] expected: &str) {
    let SecretError::Keychain { detail } = keychain_error(&error) else {
        panic!("not a keychain error");
    };
    assert_eq!(detail, expected);
}

#[test]
fn a_file_error_names_the_path() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(file(&dir)).unwrap();
    let error = no_keychain(&dir).load().unwrap_err();
    assert!(error.to_string().contains(FILE_NAME), "{error}");
}

/// A data dir that is a file: every path below it fails with "not a directory", not "not found".
fn data_dir_that_is_a_file(dir: &TempDir) -> SecretStore {
    let path = dir.path().join("a-file");
    std::fs::write(&path, "x").unwrap();
    SecretStore::with_store(path, None)
}

#[test]
fn a_read_error_other_than_not_found_is_an_error() {
    let dir = TempDir::new().unwrap();
    assert!(matches!(
        data_dir_that_is_a_file(&dir).load(),
        Err(SecretError::File { .. })
    ));
}

#[test]
fn a_remove_error_other_than_not_found_is_an_error() {
    let dir = TempDir::new().unwrap();
    assert!(matches!(
        data_dir_that_is_a_file(&dir).forget(),
        Err(SecretError::File { .. })
    ));
}
