//! What happens before the window opens: locating and opening the database.

use oh3_storage::{Database, StorageError};

/// App id for the window system (Wayland app id, X11 class) and eframe's storage name.
pub(crate) const APP_ID: &str = "oh3-studio-manager";

/// The outcome of opening the database at startup.
#[derive(Debug)]
pub(crate) enum Startup {
    /// The database is open and migrated.
    Ready(#[expect(dead_code, reason = "no feature uses the database yet")] Database),
    /// The database could not be opened; the window shows why.
    Failed(StorageError),
}

/// Opens the database in the user's data directory. Runs on the main thread before the event loop starts.
pub(crate) fn open_database() -> Startup {
    let opened = oh3_storage::default_data_dir().and_then(|dir| Database::open_in(&dir));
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
