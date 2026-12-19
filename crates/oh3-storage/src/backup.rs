//! File names and folder housekeeping of the database backups (ADR 0024).
//!
//! This layer is pure: it builds and parses the names of backup files, finds the backups in a folder, applies the
//! retention rules after a backup was written and removes stale temp files. It writes no backup, opens no SQLite
//! file and runs no thread; the callers own the clock and the order of the steps.

mod name;
mod retention;

pub use name::{BackupKind, BackupName};
pub use retention::{Pruned, backups_in, newest, prune, remove_stale_temps};
