//! The website upload (ADR 0027): the generated website files (ADR 0026) mirrored into a folder on the studio's web
//! host by SFTP. This crate holds what needs no network: the types, the errors, the synchronous [`Remote`] a transport
//! implements, the plan of what goes up and what is removed, the mirror run over any [`Remote`], the connection
//! test's write check and the host-key comparison. No thread, no clock: the caller owns timing, retries and the
//! [`UploadMap`]'s life.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use russh::keys::{HashAlg, PublicKey};

#[cfg(any(test, feature = "test-support"))]
pub mod fake;
mod mirror;
mod plan;
pub mod secret;
mod sftp;

pub use mirror::{run, test_folder};
pub use sftp::{Transport, test_connection, upload};

/// Where the files go: the server, the login and the folder. The password is not part of it, so no `Debug` output
/// of a target can show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
    /// The remote folder as the user wrote it: empty for the login folder, relative to it, or absolute.
    pub folder: String,
}

/// The login password. Its `Debug` and `Display` are `***`; only [`Password::expose()`] gives the text.
#[derive(Clone)]
pub struct Password(String);

impl Password {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// The text, for the transport's login only: never for a log, an error or the UI.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl fmt::Display for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// A server's host key: the algorithm (`ssh-ed25519`), the key in base64 as OpenSSH writes it, and its fingerprint
/// (`SHA256:` and base64 without padding), which follows from the key and is only shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    pub algorithm: String,
    pub base64: String,
    pub fingerprint: String,
}

impl HostKey {
    /// Reads a key as OpenSSH writes it, `<algorithm> <base64>` (a comment after it is ignored), as the settings keep
    /// the trusted one; the fingerprint follows from the key.
    ///
    /// # Errors
    /// The text is not a public key of a known algorithm, or its algorithm name differs from the key's.
    pub fn parse(line: &str) -> Result<Self, HostKeyError> {
        let key = PublicKey::from_openssh(line).map_err(HostKeyError::from)?;
        Self::of(&key)
    }

    /// The key a server offered, without its comment.
    pub(crate) fn of(key: &PublicKey) -> Result<Self, HostKeyError> {
        let bare = PublicKey::new(key.key_data().clone(), "");
        let line = bare.to_openssh().map_err(HostKeyError::from)?;
        let (algorithm, base64) = line.split_once(' ').unwrap_or((&line, ""));
        Ok(Self {
            algorithm: algorithm.to_string(),
            base64: base64.to_string(),
            fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        })
    }

    /// The key as `<algorithm> <base64>`, the form [`HostKey::parse()`] reads.
    pub fn to_line(&self) -> String {
        format!("{} {}", self.algorithm, self.base64)
    }
}

/// A host key text that [`HostKey::parse()`] refuses, with the key library's reason.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid host key: {detail}")]
pub struct HostKeyError {
    pub detail: String,
}

impl From<russh::keys::ssh_key::Error> for HostKeyError {
    fn from(error: russh::keys::ssh_key::Error) -> Self {
        Self {
            detail: error.to_string(),
        }
    }
}

/// How an offered host key compares with the trusted one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheck {
    Trusted,
    /// Nothing is trusted yet: the user decides on this key.
    Unknown(HostKey),
    Changed {
        trusted: HostKey,
        offered: HostKey,
    },
}

/// Compares the key the server offers with the trusted one by algorithm and key; the fingerprint is not compared, as
/// it follows from the key.
pub fn check_key(trusted: Option<&HostKey>, offered: &HostKey) -> KeyCheck {
    match trusted {
        None => KeyCheck::Unknown(offered.clone()),
        Some(trusted) if trusted.algorithm == offered.algorithm && trusted.base64 == offered.base64 => {
            KeyCheck::Trusted
        }
        Some(trusted) => KeyCheck::Changed {
            trusted: trusted.clone(),
            offered: offered.clone(),
        },
    }
}

/// What a remote folder entry is. Only `File` entries are ever written over or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Other,
}

/// One entry of a remote folder's listing: the bare name and its kind (a symlink is not followed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: String,
    pub kind: EntryKind,
}

/// The kind of a failed remote call, as the SFTP status or the transport gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteErrorKind {
    NoSuchFile,
    PermissionDenied,
    Failure,
    /// The transport's own per-call timeout.
    Timeout,
    /// The connection is gone.
    Disconnected,
    Other,
}

impl fmt::Display for RemoteErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoSuchFile => "no such file",
            Self::PermissionDenied => "permission denied",
            Self::Failure => "failure",
            Self::Timeout => "timeout",
            Self::Disconnected => "disconnected",
            Self::Other => "error",
        })
    }
}

/// A failed remote call: its kind and the server's or the transport's text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind}: {detail}")]
pub struct RemoteError {
    pub kind: RemoteErrorKind,
    pub detail: String,
}

impl RemoteError {
    pub fn new(kind: RemoteErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }
}

/// The file operations of a logged-in SFTP session, synchronous. A path is relative to the login folder unless it
/// starts with `/`; `.` is the login folder itself.
pub trait Remote {
    /// Whether `path` is a folder, following symlinks (SFTP `STAT`): a symlink to a folder counts, as a symlinked web
    /// root (`/html` to the docroot) is common; `false` when it is missing, a dangling link or something else.
    ///
    /// # Errors
    /// The server or the transport fails.
    fn exists_dir(&mut self, path: &str) -> Result<bool, RemoteError>;
    /// Makes one folder level; its parent must exist, an existing folder is a `Failure`.
    ///
    /// # Errors
    /// The server refuses or the transport fails.
    fn mkdir(&mut self, path: &str) -> Result<(), RemoteError>;
    /// The folder's entries with bare names; `path` may be a symlink to a folder (followed), an entry that is a
    /// symlink is reported as `Symlink`, not followed.
    ///
    /// # Errors
    /// The folder is missing (`NoSuchFile`), or the server or the transport fails.
    fn list(&mut self, path: &str) -> Result<Vec<RemoteEntry>, RemoteError>;
    /// Creates or truncates the file and writes `bytes` into it. The server follows a symlink at `path` and writes its
    /// target: callers never write where the listing shows anything but a regular file.
    ///
    /// # Errors
    /// The server refuses or the transport fails.
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), RemoteError>;
    /// Renames `from` over `to` atomically (`posix-rename@openssh.com`); `Ok(false)` when the server lacks that
    /// extension, and then nothing was sent.
    ///
    /// # Errors
    /// The server refuses or the transport fails.
    fn posix_rename(&mut self, from: &str, to: &str) -> Result<bool, RemoteError>;
    /// The plain SFTP rename: `to` must not exist (else `Failure`).
    ///
    /// # Errors
    /// The server refuses or the transport fails.
    fn rename(&mut self, from: &str, to: &str) -> Result<(), RemoteError>;
    /// Removes a file (not a folder: that is a `Failure`).
    ///
    /// # Errors
    /// The file is missing (`NoSuchFile`), or the server refuses or the transport fails.
    fn remove(&mut self, path: &str) -> Result<(), RemoteError>;
}

/// Why an upload or a connection test failed. No variant holds the password, so no text of one shows it.
#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    /// The name is unknown, the connection is refused or lost.
    #[error("server unreachable: {detail}")]
    Unreachable { detail: String },
    /// The run's deadline passed, or the transport timed out.
    #[error("timed out")]
    Timeout,
    /// The user or the password is wrong.
    #[error("login refused")]
    LoginRefused,
    /// No key is trusted yet; boxed, as are the keys below, to keep the error small.
    #[error("unknown host key {} ({})", .0.fingerprint, .0.algorithm)]
    KeyUnknown(Box<HostKey>),
    #[error("host key changed from {} to {}", trusted.fingerprint, offered.fingerprint)]
    KeyChanged {
        trusted: Box<HostKey>,
        offered: Box<HostKey>,
    },
    /// The folder cannot be made, listed or written (`path` is the remote path that failed).
    #[error("folder {path}: {source}")]
    Folder { path: String, source: RemoteError },
    /// One file's write, rename or remove failed (`name` is the bare file name).
    #[error("{name}: {source}")]
    File { name: String, source: RemoteError },
    /// A local file cannot be read or is too large.
    #[error("{}: {source}", path.display())]
    Local { path: PathBuf, source: std::io::Error },
    #[error("{detail}")]
    Other { detail: String },
}

impl UploadError {
    /// Whether trying again later can help: not after a refused login (servers penalise repeated wrong passwords and
    /// shared hosts ban addresses) nor a key the user has not trusted.
    pub fn retries(&self) -> bool {
        !matches!(self, Self::LoginRefused | Self::KeyUnknown(_) | Self::KeyChanged { .. })
    }
}

/// The bytes last uploaded per file name, kept in memory for a session. A file whose bytes equal its entry is not
/// uploaded again; an empty map uploads all files.
#[derive(Clone, Default)]
pub struct UploadMap(BTreeMap<String, Vec<u8>>);

impl UploadMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets every entry, so the next run uploads all files.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `bytes` are what went up last as `name`.
    pub(crate) fn holds(&self, name: &str, bytes: &[u8]) -> bool {
        self.0.get(name).is_some_and(|held| held == bytes)
    }

    /// Notes that `bytes` went up as `name`.
    pub(crate) fn record(&mut self, name: &str, bytes: &[u8]) {
        self.0.insert(name.to_string(), bytes.to_vec());
    }
}

impl fmt::Debug for UploadMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.0.iter().map(|(name, bytes)| (name, bytes.len())))
            .finish()
    }
}

/// What a mirror run did, in files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub uploaded: usize,
    pub removed: usize,
}

/// The connection test's verdict on the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestOutcome {
    /// A file can be written into it and removed.
    Writable,
    /// It does not exist yet: the first upload creates it.
    FolderMissing,
}

#[cfg(test)]
mod tests;
