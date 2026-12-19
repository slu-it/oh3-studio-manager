//! The database backups (ADR 0024).
//!
//! `name` and `retention` are pure: they build and parse the names of backup files, find the backups in a folder,
//! apply the retention rules after a backup was written and remove stale temp files. `write` writes a backup of the
//! live database through a staging file, and `restore` checks, stages and swaps in a picked file. Nothing here runs a
//! thread; the callers own the clock, the thread and the order of the steps.

mod name;
mod restore;
mod retention;
mod write;

pub use name::{BackupKind, BackupName};
pub use restore::{NotRestorable, StagedRestore, stage_restore, swap_in};
pub use retention::{Pruned, backups_in, newest, prune, remove_stale_temps};
pub(crate) use write::write_backup;
pub use write::{BACKUP_DIR_NAME, BackupSource, BackupTarget, STAGING_DIR_NAME, Written};
