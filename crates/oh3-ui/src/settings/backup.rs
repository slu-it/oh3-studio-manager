//! The backup settings: the folder and the interval (ADR 0024), stored beside the display settings (ADR 0010).

use std::path::{Path, PathBuf};

use oh3_core::BackupInterval;
use oh3_storage::{BACKUP_DIR_NAME, BackupTarget};

/// Storage key of the picked backup folder; missing or empty means the default folder.
const FOLDER_KEY: &str = "backup_folder";
/// Storage key of the backup interval's code (`off|15|30|60|120|240`).
const INTERVAL_KEY: &str = "backup_interval";

/// Where and how often the database is backed up. Kept apart from the `Copy` [`super::Settings`]: it holds a path.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BackupSettings {
    /// The folder the user picked; `None` is the default folder `backups` in the data folder.
    pub folder: Option<PathBuf>,
    pub interval: BackupInterval,
}

impl BackupSettings {
    /// Reads the stored folder and interval; missing storage, missing keys, an empty folder and an unknown interval
    /// give the defaults, each value on its own.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let read = |key: &str| storage.and_then(|storage| storage.get_string(key));
        Self {
            folder: read(FOLDER_KEY).filter(|folder| !folder.is_empty()).map(PathBuf::from),
            interval: read(INTERVAL_KEY).map_or_else(Default::default, |code| BackupInterval::from_code(&code)),
        }
    }

    /// Writes the folder (empty for the default one) and the interval; eframe flushes them to the file.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        // The picker refuses a folder whose path is not UTF-8 (ADR 0024), so the lossy text is the path itself.
        let folder = self
            .folder
            .as_ref()
            .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned());
        storage.set_string(FOLDER_KEY, folder);
        storage.set_string(INTERVAL_KEY, self.interval.code().to_owned());
    }

    /// The folder backups go to: the default one in `data_dir`, or the picked one.
    pub fn target(&self, data_dir: &Path) -> BackupTarget {
        match &self.folder {
            None => BackupTarget::Default(data_dir.join(BACKUP_DIR_NAME)),
            Some(folder) => BackupTarget::Picked(folder.clone()),
        }
    }

    /// The folders a pre-update backup is tried in, in this order: the [`BackupSettings::target`], then the default one
    /// in `data_dir`, left out when it is the first (ADR 0024).
    pub fn pre_update_targets(&self, data_dir: &Path) -> Vec<BackupTarget> {
        let mut targets = vec![self.target(data_dir)];
        let default = BackupTarget::Default(data_dir.join(BACKUP_DIR_NAME));
        if targets[0] != default {
            targets.push(default);
        }
        targets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MemoryStorage;
    use eframe::Storage as _;
    use rstest::rstest;

    fn stored(folder: Option<&str>, interval: Option<&str>) -> MemoryStorage {
        let mut storage = MemoryStorage::default();
        if let Some(folder) = folder {
            storage.set_string(FOLDER_KEY, folder.to_owned());
        }
        if let Some(interval) = interval {
            storage.set_string(INTERVAL_KEY, interval.to_owned());
        }
        storage
    }

    #[rstest]
    #[case::missing_keys(None, None)]
    #[case::empty_folder_unknown_interval(Some(""), Some("90"))]
    #[case::empty_interval(Some(""), Some(""))]
    fn missing_or_bad_values_give_the_default_folder_and_an_hour(
        #[case] folder: Option<&str>,
        #[case] interval: Option<&str>,
    ) {
        let settings = BackupSettings::load(Some(&stored(folder, interval)));

        assert_eq!(settings.folder, None);
        assert_eq!(settings.interval, BackupInterval::Hour1);
    }

    #[test]
    fn no_storage_gives_the_default_folder_and_an_hour() {
        assert_eq!(
            BackupSettings::load(None),
            BackupSettings {
                folder: None,
                interval: BackupInterval::Hour1
            }
        );
    }

    #[test]
    fn stored_values_are_loaded() {
        let settings = BackupSettings::load(Some(&stored(Some("/Volumes/Cloud/OH3"), Some("15"))));

        assert_eq!(settings.folder, Some(PathBuf::from("/Volumes/Cloud/OH3")));
        assert_eq!(settings.interval, BackupInterval::Minutes15);
    }

    #[rstest]
    #[case::default_folder(None, BackupInterval::Off, "", "off")]
    #[case::spaces_and_umlauts(
        Some("/Users/stefan/Library/Mobile Documents/Sicherungen für Bücher"),
        BackupInterval::Hours4,
        "/Users/stefan/Library/Mobile Documents/Sicherungen für Bücher",
        "240"
    )]
    fn saved_backup_settings_load_again(
        #[case] folder: Option<&str>,
        #[case] interval: BackupInterval,
        #[case] stored_folder: &str,
        #[case] stored_interval: &str,
    ) {
        let settings = BackupSettings {
            folder: folder.map(PathBuf::from),
            interval,
        };
        let mut storage = stored(Some("/old/folder"), Some("30"));

        settings.save(&mut storage);

        assert_eq!(storage.get_string(FOLDER_KEY).as_deref(), Some(stored_folder));
        assert_eq!(storage.get_string(INTERVAL_KEY).as_deref(), Some(stored_interval));
        assert_eq!(BackupSettings::load(Some(&storage)), settings);
    }

    #[test]
    fn the_default_folder_is_backups_in_the_data_folder() {
        let settings = BackupSettings::default();

        assert_eq!(
            settings.target(Path::new("/data/oh3")),
            BackupTarget::Default(PathBuf::from("/data/oh3/backups"))
        );
    }

    #[test]
    fn the_pre_update_targets_are_the_picked_folder_then_the_default_one() {
        let picked = BackupSettings {
            folder: Some(PathBuf::from("/cloud")),
            ..BackupSettings::default()
        };

        assert_eq!(
            picked.pre_update_targets(Path::new("/data")),
            [
                BackupTarget::Picked(PathBuf::from("/cloud")),
                BackupTarget::Default(PathBuf::from("/data/backups"))
            ]
        );
    }

    #[test]
    fn the_default_folder_is_a_pre_update_target_once() {
        assert_eq!(
            BackupSettings::default().pre_update_targets(Path::new("/data")),
            [BackupTarget::Default(PathBuf::from("/data/backups"))]
        );
    }

    #[test]
    fn a_picked_folder_is_the_target_as_picked() {
        let settings = BackupSettings {
            folder: Some(PathBuf::from("/Volumes/Cloud/OH3")),
            ..BackupSettings::default()
        };

        assert_eq!(
            settings.target(Path::new("/data/oh3")),
            BackupTarget::Picked(PathBuf::from("/Volumes/Cloud/OH3"))
        );
    }
}
