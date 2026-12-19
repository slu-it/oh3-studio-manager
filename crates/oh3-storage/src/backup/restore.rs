//! Checking and staging a picked file for a restore, and swapping it in (ADR 0024).

/// Why a picked file cannot be restored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotRestorable {
    /// A `-wal` file lies beside it: a program still has it open, or left changes the file alone lacks.
    #[error("a -wal file lies beside it, so it is still in use or incomplete")]
    InUse,
    /// It is no SQLite database.
    #[error("it is no SQLite database")]
    NotDatabase,
    /// Its `quick_check` failed with this text.
    #[error("its check failed: {0}")]
    Damaged(String),
    /// It has schema version 0: no database of this app.
    #[error("it holds no schema of this app (schema version 0)")]
    NoSchema,
    /// A newer app version wrote it.
    #[error("it has schema version {found}, but this app knows only up to {known}")]
    TooNew { found: u32, known: u32 },
}
