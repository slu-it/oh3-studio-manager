//! What happens before the first frame: locating and opening the database, with the backup before an update.

use std::path::{Path, PathBuf};

use jiff::{Timestamp, ZonedDateTime};
use oh3_storage::{BACKUP_DIR_NAME, BackupTarget, Database, StorageError};
use oh3_ui::settings::BackupSettings;

/// App id for the window system (Wayland app id, X11 class) and eframe's storage name.
pub(crate) const APP_ID: &str = "oh3-studio-manager";

/// The outcome of opening the database at startup.
#[derive(Debug)]
pub(crate) enum Startup {
    /// The database is open and migrated.
    Ready(Database),
    /// The database could not be opened; the window shows why.
    Failed(StorageError),
}

/// Now on the Berlin wall clock, the time a pre-update backup is named for.
pub(crate) fn berlin_now() -> ZonedDateTime {
    Timestamp::now().to_zoned_datetime(oh3_core::berlin().clone())
}

/// The folders a pre-update backup is tried in, in this order: the settings' folder, then the default one in
/// `data_dir`, which is left out when it is the first (ADR 0024).
pub(crate) fn backup_targets(backup: &BackupSettings, data_dir: &Path) -> Vec<BackupTarget> {
    let mut targets = vec![backup.target(data_dir)];
    let default = BackupTarget::Default(data_dir.join(BACKUP_DIR_NAME));
    if targets[0] != default {
        targets.push(default);
    }
    targets
}

/// Opens the database in `data_dir`, writing a pre-update backup first when it must be migrated. Runs on the main
/// thread before the first frame; it blocks on purpose.
pub(crate) fn open_database(
    data_dir: Result<PathBuf, StorageError>,
    backup: &BackupSettings,
    now: &ZonedDateTime,
) -> Startup {
    let opened = data_dir.and_then(|dir| Database::open_in_with_backup(&dir, &backup_targets(backup, &dir), now));
    match opened {
        Ok(db) => {
            tracing::info!(path = %db.path().display(), "database open");
            Startup::Ready(db)
        }
        Err(err) => {
            tracing::error!(%err, "cannot open database");
            Startup::Failed(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::old_database::{make_version_one, studios_in, version_of};
    use jiff::civil::date;
    use oh3_storage::{BACKUP_DIR_NAME, BackupKind, BackupName, DATABASE_FILE_NAME};

    fn at() -> ZonedDateTime {
        date(2026, 12, 19).at(14, 0, 5, 0).in_tz("Europe/Berlin").unwrap()
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn pre_update_name() -> String {
        BackupName::new(&at(), BackupKind::PreUpdate).file_name()
    }

    #[test]
    fn the_time_a_backup_is_named_for_is_now_on_the_berlin_clock() {
        let before = Timestamp::now();
        let now = berlin_now();
        let after = Timestamp::now();

        assert_eq!(now.time_zone().iana_name(), Some("Europe/Berlin"));
        assert!(
            (before..=after).contains(&now.timestamp()),
            "{now} not between {before} and {after}"
        );
    }

    #[test]
    fn an_older_database_is_backed_up_in_the_default_folder_when_the_picked_one_is_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let file = make_version_one(&data);
        let backup = BackupSettings {
            folder: Some(tmp.path().join("missing cloud drive")),
            ..BackupSettings::default()
        };

        let startup = open_database(Ok(data.clone()), &backup, &at());

        assert!(matches!(startup, Startup::Ready(_)), "{startup:?}");
        let folder = data.join(BACKUP_DIR_NAME);
        assert_eq!(names_in(&folder), [pre_update_name()]);
        assert_eq!(version_of(&folder.join(pre_update_name())), 1);
        assert_eq!(studios_in(&folder.join(pre_update_name())), ["Alt"]);
        drop(startup);
        assert_eq!(version_of(&file), 3, "migrated after the backup");
    }

    #[test]
    fn an_older_database_is_backed_up_in_the_picked_folder_when_it_works() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        make_version_one(&data);
        let picked = tmp.path().join("picked");
        std::fs::create_dir(&picked).unwrap();
        let backup = BackupSettings {
            folder: Some(picked.clone()),
            ..BackupSettings::default()
        };

        let startup = open_database(Ok(data.clone()), &backup, &at());

        assert!(matches!(startup, Startup::Ready(_)), "{startup:?}");
        assert_eq!(names_in(&picked), [pre_update_name()]);
        assert!(
            !data.join(BACKUP_DIR_NAME).exists(),
            "the default folder is only the second try"
        );
    }

    #[test]
    fn no_folder_that_works_fails_the_start_and_leaves_the_file_as_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let file = make_version_one(&data);
        // A file where the default folder would be: it cannot be created.
        std::fs::write(data.join(BACKUP_DIR_NAME), "in the way").unwrap();
        let backup = BackupSettings {
            folder: Some(tmp.path().join("missing cloud drive")),
            ..BackupSettings::default()
        };

        let startup = open_database(Ok(data.clone()), &backup, &at());

        assert!(
            matches!(startup, Startup::Failed(StorageError::PreUpdateBackup { .. })),
            "{startup:?}"
        );
        assert_eq!(version_of(&file), 1);
        assert!(data.join(DATABASE_FILE_NAME).exists());
    }

    #[test]
    fn a_missing_data_dir_fails_the_start_with_its_error() {
        let startup = open_database(Err(StorageError::NoDataDir), &BackupSettings::default(), &at());

        assert!(
            matches!(startup, Startup::Failed(StorageError::NoDataDir)),
            "{startup:?}"
        );
    }

    #[test]
    fn the_targets_are_the_picked_folder_then_the_default_one() {
        let data = Path::new("/data");
        let picked = BackupSettings {
            folder: Some(PathBuf::from("/cloud")),
            ..BackupSettings::default()
        };

        assert_eq!(
            backup_targets(&picked, data),
            [
                BackupTarget::Picked(PathBuf::from("/cloud")),
                BackupTarget::Default(data.join(BACKUP_DIR_NAME))
            ]
        );
    }

    #[test]
    fn the_default_folder_is_tried_once() {
        let data = Path::new("/data");

        assert_eq!(
            backup_targets(&BackupSettings::default(), data),
            [BackupTarget::Default(data.join(BACKUP_DIR_NAME))]
        );
    }
}
