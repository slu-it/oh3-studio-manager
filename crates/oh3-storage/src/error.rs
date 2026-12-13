use std::path::PathBuf;

use oh3_core::{BookingId, BookingTypeId, NameError, StudioId};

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

    /// Another booking type already has this name, ignoring case; nothing was written.
    #[error("a booking type named {name:?} exists already (ignoring case)")]
    DuplicateTypeName { name: String },

    /// No booking type has this id (it may have been deleted); nothing was changed.
    #[error("there is no booking type with id {id}")]
    BookingTypeNotFound { id: BookingTypeId },

    /// A new booking type order does not list every stored type exactly once; the order was left unchanged.
    #[error("the new booking type order does not list every booking type exactly once")]
    TypeReorderMismatch,

    /// A stored booking type name breaks the name rule (the file was changed outside the app).
    #[error("booking type {id} has an invalid name in the database: {reason}")]
    InvalidTypeName { id: BookingTypeId, reason: NameError },

    /// No booking has this id (it may have been deleted); nothing was changed.
    #[error("there is no booking with id {id}")]
    BookingNotFound { id: BookingId },

    /// A stored booking breaks the booking rules (the file was changed outside the app).
    #[error("booking {id} has invalid data in the database: {reason}")]
    InvalidBooking { id: BookingId, reason: String },
}
