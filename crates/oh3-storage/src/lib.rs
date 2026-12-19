//! Data directory resolution and the SQLite database of OH3 Studio Manager.

mod backup;
mod bookings;
mod customers;
mod data_dir;
mod database;
mod entries;
mod entry_types;
mod error;
mod migrations;
mod planning;
#[cfg(test)]
mod schema_diagram;
mod studios;
#[cfg(test)]
mod test_support;

pub use backup::{
    BACKUP_DIR_NAME, BackupKind, BackupName, BackupSource, BackupTarget, NotRestorable, Pruned, STAGING_DIR_NAME,
    StagedRestore, Written, backups_in, newest, prune, remove_stale_temps, stage_restore, swap_in,
};
pub use customers::Upcoming;
pub use data_dir::{APP_DIR_NAME, DATA_DIR_ENV, data_dir_in, default_data_dir};
pub use database::{DATABASE_FILE_NAME, Database};
pub use error::StorageError;
