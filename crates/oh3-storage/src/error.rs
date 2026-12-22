use std::path::PathBuf;

use crate::backup::NotRestorable;
use jiff::civil::Date;
use oh3_core::{BookingId, CustomerId, EntryId, EntryTypeId, NameError, StudioId};

/// Everything that can go wrong while locating or opening the database, or
/// querying and changing its data.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// The OS reports no per-user data directory (no home directory).
    #[error("the operating system reports no data directory for this user")]
    NoDataDir,

    /// The data directory could not be created.
    #[error("cannot create data directory {path}: {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// The database file could not be opened or read, e.g. because it is not an SQLite database.
    #[error("cannot open database {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },

    /// The database was written by a newer app version; nothing was written to it.
    #[error("database {path} has schema version {found}, but this app knows only up to {known}; update the app")]
    SchemaTooNew { path: PathBuf, found: u32, known: u32 },

    /// A schema migration failed; the whole run was rolled back, no migration of this run was kept.
    #[error("cannot migrate database {path} to schema version {version}: {source}")]
    Migrate {
        path: PathBuf,
        version: u32,
        #[source]
        source: rusqlite::Error,
    },

    /// A statement on the open database failed.
    #[error("database query failed: {source}")]
    Query {
        #[source]
        source: rusqlite::Error,
    },

    /// No studio has this id (it may have been deleted); nothing was changed.
    #[error("there is no studio with id {id}")]
    StudioNotFound { id: StudioId },

    /// A new studio order does not list every stored studio exactly once; the order was left unchanged.
    #[error("the new studio order does not list every studio exactly once")]
    ReorderMismatch,

    /// A stored studio name breaks the name rule (the file was changed outside the app).
    #[error("studio {id} has an invalid name in the database: {reason}")]
    InvalidStudioName { id: StudioId, reason: NameError },

    /// A stored studio colour is no known key (the file was changed outside the app, or written by a newer app).
    #[error("studio {id} has an unknown colour in the database: {key:?}")]
    InvalidStudioColor { id: StudioId, key: String },

    /// A stored entry type pattern is no known key (the file was changed outside the app, or written by a newer app).
    #[error("entry type {id} has an unknown pattern in the database: {key:?}")]
    InvalidTypePattern { id: EntryTypeId, key: String },

    /// A stored entry type planning role is no known key (the file was changed outside the app, or written by a newer
    /// app).
    #[error("entry type {id} has an unknown planning role in the database: {key:?}")]
    InvalidTypeStaffing { id: EntryTypeId, key: String },

    /// Another entry type already has this name, ignoring case; nothing was written.
    #[error("an entry type named {name:?} exists already (ignoring case)")]
    DuplicateTypeName { name: String },

    /// No entry type has this id (it may have been deleted); nothing was changed.
    #[error("there is no entry type with id {id}")]
    EntryTypeNotFound { id: EntryTypeId },

    /// A new entry type order does not list every stored type exactly once; the order was left unchanged.
    #[error("the new entry type order does not list every entry type exactly once")]
    TypeReorderMismatch,

    /// A stored entry type name breaks the name rule (the file was changed outside the app).
    #[error("entry type {id} has an invalid name in the database: {reason}")]
    InvalidTypeName { id: EntryTypeId, reason: NameError },

    /// No entry has this id (it may have been deleted); nothing was changed.
    #[error("there is no entry with id {id}")]
    EntryNotFound { id: EntryId },

    /// A stored entry breaks the entry rules (the file was changed outside the app).
    #[error("entry {id} has invalid data in the database: {reason}")]
    InvalidEntry { id: EntryId, reason: String },

    /// Another customer who is not archived has this email already, ignoring case; nothing was written.
    #[error("another customer has the email {email:?} already (ignoring case)")]
    DuplicateCustomerEmail { email: String },

    /// No customer has this id, or only an archived one where that does not count; nothing was changed.
    #[error("there is no customer with id {id}")]
    CustomerNotFound { id: CustomerId },

    /// The customer has bookings or entries from today on and so cannot be archived; nothing was changed.
    #[error("the customer still has {bookings} upcoming bookings and {entries} upcoming entries")]
    CustomerHasUpcoming { bookings: u64, entries: u64 },

    /// The change would give a deleted customer an upcoming booking or entry that was not one of theirs before
    /// ([`oh3_core::refused_for_deleted`]); nothing was changed.
    #[error("customer {id} is deleted and gets no upcoming booking or entry")]
    UpcomingForDeletedCustomer { id: CustomerId },

    /// A stored customer breaks the customer rules (the file was changed outside the app).
    #[error("customer {id} has invalid data in the database: {reason}")]
    InvalidCustomer { id: CustomerId, reason: String },

    /// No booking has this id, or only an archived one; nothing was changed.
    #[error("there is no booking with id {id}")]
    BookingNotFound { id: BookingId },

    /// An entry of the booking cannot be moved to the booking's new day ([`oh3_core::moved_to_day`]): the clock skips
    /// one of its times there, or its end would not be after its start, because it lies in the hour that happens twice
    /// on its own day; nothing was changed.
    #[error(
        "entry {id} cannot be moved to {day}: that day lacks one of its times, or it would not end after its start"
    )]
    EntryCannotMove { id: EntryId, day: Date },

    /// An entry of a booking must start on the booking's day; nothing was changed.
    #[error("the entry does not start on {day}, the day of its booking")]
    EntryNotOnBookingDay { day: Date },

    /// The `planning` table has no row (the file was changed outside the app); nothing was written.
    #[error("the database has no planning settings")]
    PlanningMissing,

    /// The stored number of people working is not 1 to 9 (the file was changed outside the app).
    #[error("the number of people working in the database is not 1 to 9: {stored}")]
    InvalidPeopleWorking { stored: i64 },

    /// The stored break is not 5 to 60 minutes in steps of 5 (the file was changed outside the app).
    #[error("the break in the database is not 5 to 60 minutes in steps of 5: {stored}")]
    InvalidBreakLength { stored: i64 },

    /// The stored rest days are not the bits of a set of weekdays (the file was changed outside the app).
    #[error("the rest days in the database are not a set of weekdays (0 to 127): {stored}")]
    InvalidRestDays { stored: i64 },

    /// A stored booking breaks the booking rules (the file was changed outside the app).
    #[error("booking {id} has invalid data in the database: {reason}")]
    InvalidBooking { id: BookingId, reason: String },

    /// The backup folder the user picked does not exist or is no folder; nothing was created (ADR 0024).
    #[error("backup folder {path} does not exist or is no folder")]
    BackupFolderMissing { path: PathBuf },

    /// A file step of a backup or restore failed on this file or folder; the temp and staging files of the step were
    /// removed.
    #[error("backup failed at {path}: {source}")]
    BackupIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// The staging copy of a backup or restore failed its `quick_check`; it was removed.
    #[error("the backup copy {path} failed its check: {detail}")]
    BackupCheck { path: PathBuf, detail: String },

    /// The file picked for a restore cannot be restored; nothing was changed.
    #[error("{path} cannot be restored: {reason}")]
    NotRestorable { path: PathBuf, reason: NotRestorable },

    /// The database still has a `-wal`, `-shm` or `-journal` file beside it: some connection or program has it open, or
    /// left changes behind. Nothing was changed.
    #[error("database {path} is still in use (its -wal, -shm or -journal file exists)")]
    DatabaseInUse { path: PathBuf },

    /// The backup before a schema migration failed in every folder tried; nothing was migrated or written.
    #[error(
        "no backup before the update could be written, so the database was not updated: {}",
        attempts_text(attempts)
    )]
    PreUpdateBackup { attempts: Vec<(PathBuf, String)> },
}

/// The folders tried for a pre-update backup with their errors, for [`StorageError::PreUpdateBackup`].
fn attempts_text(attempts: &[(PathBuf, String)]) -> String {
    if attempts.is_empty() {
        return "no backup folder was given".to_owned();
    }
    attempts
        .iter()
        .map(|(path, error)| format!("{}: {error}", path.display()))
        .collect::<Vec<_>>()
        .join("; ")
}
