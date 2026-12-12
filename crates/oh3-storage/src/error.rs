use std::path::PathBuf;

/// Everything that can go wrong while locating or opening the database.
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
}
