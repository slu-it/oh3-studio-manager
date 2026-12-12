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

/// The app's data directory for the current user. Does not create it.
///
/// # Errors
/// [`StorageError::NoDataDir`] when the OS reports no data directory.
pub fn default_data_dir() -> Result<PathBuf, StorageError> {
    dirs::data_dir()
        .map(|base| data_dir_in(&base))
        .ok_or(StorageError::NoDataDir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_app_folder_below_base() {
        let base = Path::new("/home/someone/.local/share");
        assert_eq!(data_dir_in(base), base.join(APP_DIR_NAME));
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
