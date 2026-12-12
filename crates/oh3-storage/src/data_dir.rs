use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::StorageError;

/// Name of the app's folder inside the OS data directory.
///
/// macOS: the bundle id, giving `~/Library/Application Support/de.oh3-studios.manager`.
/// Elsewhere: the technical name, giving `$XDG_DATA_HOME/oh3-studio-manager` (usually `~/.local/share/...`).
/// Changing it strands existing user data (ADR 0003).
#[cfg(target_os = "macos")]
pub const APP_DIR_NAME: &str = "de.oh3-studios.manager";
/// Name of the app's folder inside the OS data directory (see the macOS variant).
#[cfg(not(target_os = "macos"))]
pub const APP_DIR_NAME: &str = "oh3-studio-manager";

/// The app's data directory below an OS data directory `base`.
pub fn data_dir_in(base: &Path) -> PathBuf {
    base.join(APP_DIR_NAME)
}

/// Environment variable that replaces the data directory, used as given (no app folder appended; a relative value is
/// relative to the working directory). For development (`local-dev.sh`) and tests, so they never touch the real
/// data. Empty counts as unset.
pub const DATA_DIR_ENV: &str = "OH3_DATA_DIR";

/// The app's data directory for the current user: [`DATA_DIR_ENV`] if set, else the app folder in the OS data
/// directory. Does not create it.
///
/// # Errors
/// [`StorageError::NoDataDir`] when neither is available.
pub fn default_data_dir() -> Result<PathBuf, StorageError> {
    data_dir_from(std::env::var_os(DATA_DIR_ENV).as_deref(), dirs::data_dir())
}

/// [`default_data_dir`] with its inputs passed in: the override variable's value and the OS data directory.
fn data_dir_from(override_dir: Option<&OsStr>, os_data_dir: Option<PathBuf>) -> Result<PathBuf, StorageError> {
    match override_dir.filter(|dir| !dir.is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => os_data_dir
            .map(|base| data_dir_in(&base))
            .ok_or(StorageError::NoDataDir),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn data_dir_is_app_folder_below_base() {
        let base = Path::new("/home/someone/.local/share");
        assert_eq!(data_dir_in(base), base.join(APP_DIR_NAME));
    }

    #[rstest]
    #[case::override_is_used_as_given(Some("/tmp/dev-data"), Some("/os/data"), "/tmp/dev-data")]
    #[case::override_works_without_an_os_data_dir(Some("/tmp/dev-data"), None, "/tmp/dev-data")]
    #[case::empty_override_counts_as_unset(Some(""), Some("/os/data"), "/os/data/<app>")]
    #[case::without_override_the_os_data_dir_is_used(None, Some("/os/data"), "/os/data/<app>")]
    fn data_dir_from_picks_the_override_or_the_os_data_dir(
        #[case] override_dir: Option<&str>,
        #[case] os_data_dir: Option<&str>,
        #[case] expected: &str,
    ) {
        let dir = data_dir_from(override_dir.map(OsStr::new), os_data_dir.map(PathBuf::from)).unwrap();
        assert_eq!(dir, PathBuf::from(expected.replace("<app>", APP_DIR_NAME)));
    }

    #[test]
    fn no_override_and_no_os_data_dir_is_an_error() {
        assert!(matches!(data_dir_from(None, None), Err(StorageError::NoDataDir)));
    }

    // The folder name is part of where user data lives: changing it strands existing data.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_folder_is_the_bundle_id() {
        assert_eq!(APP_DIR_NAME, "de.oh3-studios.manager");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn non_macos_folder_is_the_technical_name() {
        assert_eq!(APP_DIR_NAME, "oh3-studio-manager");
    }
}
