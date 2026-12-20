//! The upload password's store (ADR 0027): the system keychain through keyring-core (the login Keychain on macOS,
//! the Secret Service elsewhere on Unix), and only where no keychain store can be made at all, the file
//! `<data dir>/website-upload.secret`. A store that exists but refuses (a dismissed prompt, a locked keyring) is an
//! error: the user refused the keychain, so the password is never quietly written to a file instead.
//!
//! Every call may block (D-Bus, a macOS prompt): call it off the UI thread. No `Debug`, `Display` or error text
//! holds the password.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry};

use crate::Password;

/// The keychain item's service name.
const SERVICE: &str = "de.oh3-studios.manager";
/// The keychain item's account name.
const ACCOUNT: &str = "website-upload";
/// The fallback file's name in the data dir.
const FILE_NAME: &str = "website-upload.secret";
/// The fallback file's temp name; renamed over [`FILE_NAME`].
const TEMP_NAME: &str = ".website-upload.secret.tmp";
/// The most a fallback file may hold; a longer one is refused unread.
const MAX_FILE_BYTES: u64 = 1024;

/// Where a password is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Keychain,
    File,
}

/// What went wrong with the keychain or the fallback file. Never holds the password.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SecretError {
    #[error("keychain: {detail}")]
    Keychain { detail: String },
    #[error("password file {}: {detail}", path.display())]
    File { path: PathBuf, detail: String },
}

/// The password store of one data dir. Set up once by [`SecretStore::new()`].
pub struct SecretStore {
    data_dir: PathBuf,
    /// `Some` when a keychain store was made and set as keyring-core's default.
    store: Option<Arc<CredentialStore>>,
}

impl fmt::Debug for SecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretStore")
            .field("data_dir", &self.data_dir)
            .field("place", &self.place())
            .finish_non_exhaustive()
    }
}

impl SecretStore {
    /// Makes the platform's keychain store and sets it as keyring-core's default; where none can be made (no
    /// session bus, no Secret Service, an unsupported OS) the store uses the file. Never fails. May block.
    pub fn new(data_dir: PathBuf) -> SecretStore {
        Self::with_store(data_dir, platform_store())
    }

    /// A store over the given keychain store (the mock in tests), or over none, which forces the file.
    pub(crate) fn with_store(data_dir: PathBuf, store: Option<Arc<CredentialStore>>) -> SecretStore {
        if let Some(store) = &store {
            keyring_core::set_default_store(store.clone());
        }
        SecretStore { data_dir, store }
    }

    /// Where a save goes.
    pub fn place(&self) -> Where {
        if self.store.is_some() {
            Where::Keychain
        } else {
            Where::File
        }
    }

    /// Keeps the password: in the keychain, removing an old fallback file; without a keychain, in the file (temp
    /// file with mode `0600`, renamed over the old one).
    ///
    /// # Errors
    /// The keychain refuses (also when it is only locked: no fallback then), or the file cannot be written. In the keychain case the
    /// password is stored even when removing the old fallback file fails (that is the error returned then).
    /// Blocking: call off the UI thread.
    pub fn save(&self, password: &Password) -> Result<Where, SecretError> {
        if self.store.is_none() {
            self.save_file(password)?;
            return Ok(Where::File);
        }
        Self::entry()?
            .set_password(password.expose())
            .map_err(|error| keychain_error(&error))?;
        // The keychain works again: an old fallback file would only keep a second copy.
        remove_file(&self.file_path())?;
        Ok(Where::Keychain)
    }

    /// The stored password and where it was found: the keychain first, then the file (an old fallback).
    ///
    /// # Errors
    /// The keychain refuses or fails, or the file is no regular file, longer than 1 KB or no UTF-8.
    /// Blocking: call off the UI thread.
    pub fn load(&self) -> Result<Option<(Password, Where)>, SecretError> {
        if self.store.is_some() {
            match Self::entry()?.get_password() {
                Ok(text) => return Ok(Some((Password::new(text), Where::Keychain))),
                Err(keyring_core::Error::NoEntry) => {}
                Err(error) => return Err(keychain_error(&error)),
            }
        }
        Ok(self.load_file()?.map(|password| (password, Where::File)))
    }

    /// Removes the password from the keychain and the file; what is not there is fine.
    ///
    /// # Errors
    /// The keychain refuses or fails, or the file cannot be removed. Blocking: call off the UI thread.
    pub fn forget(&self) -> Result<(), SecretError> {
        if self.store.is_some() {
            match Self::entry()?.delete_credential() {
                Ok(()) | Err(keyring_core::Error::NoEntry) => {}
                Err(error) => return Err(keychain_error(&error)),
            }
        }
        remove_file(&self.file_path())
    }

    /// Temp file with mode `0600`, synced, renamed over the file; our own temp file is removed on error.
    fn save_file(&self, password: &Password) -> Result<(), SecretError> {
        let temp = self.data_dir.join(TEMP_NAME);
        // A stale temp file may have other permissions: start from none.
        remove_file(&temp)?;
        let written =
            write_private(&temp, password.expose().as_bytes()).and_then(|()| std::fs::rename(&temp, self.file_path()));
        written.map_err(|error| {
            let _ = std::fs::remove_file(&temp);
            file_error(&temp, error)
        })
    }

    /// The fallback file's password: `None` when there is no file or it is empty.
    fn load_file(&self) -> Result<Option<Password>, SecretError> {
        let path = self.file_path();
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(file_error(&path, error)),
        };
        if !meta.is_file() {
            return Err(file_error(&path, "not a regular file"));
        }
        // At most one byte more than allowed is read, so a huge or growing file is never read whole.
        let mut bytes = Vec::new();
        File::open(&path)
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| file_error(&path, error))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(file_error(&path, "longer than 1 KB"));
        }
        let text = String::from_utf8(bytes).map_err(|_| file_error(&path, "not valid UTF-8"))?;
        Ok((!text.is_empty()).then(|| Password::new(text)))
    }

    fn file_path(&self) -> PathBuf {
        self.data_dir.join(FILE_NAME)
    }

    fn entry() -> Result<Entry, SecretError> {
        Entry::new(SERVICE, ACCOUNT).map_err(|error| keychain_error(&error))
    }
}

#[cfg(target_os = "macos")]
fn platform_store() -> Option<Arc<CredentialStore>> {
    apple_native_keyring_store::keychain::Store::new()
        .ok()
        .map(|s| s as Arc<CredentialStore>)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_store() -> Option<Arc<CredentialStore>> {
    zbus_secret_service_keyring_store::Store::new()
        .ok()
        .map(|s| s as Arc<CredentialStore>)
}

#[cfg(not(unix))]
fn platform_store() -> Option<Arc<CredentialStore>> {
    None
}

fn keychain_error(error: &keyring_core::Error) -> SecretError {
    SecretError::Keychain {
        detail: keychain_detail(error),
    }
}

/// The keyring error's text; variants that hold secret bytes or values are a fixed text.
fn keychain_detail(error: &keyring_core::Error) -> String {
    use keyring_core::Error;
    match error {
        Error::BadEncoding(_) => "the stored value is not valid UTF-8".to_string(),
        Error::BadDataFormat(..) => "the stored value is malformed".to_string(),
        Error::Invalid(attribute, _) => format!("the value of '{attribute}' is invalid"),
        Error::Ambiguous(_) => "more than one matching keychain item".to_string(),
        other => other.to_string(),
    }
}

/// Creates `path` new (mode `0600` on Unix), writes and syncs it.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Removes a file; a missing one is fine.
fn remove_file(path: &Path) -> Result<(), SecretError> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(file_error(path, error)),
        _ => Ok(()),
    }
}

fn file_error(path: &Path, detail: impl fmt::Display) -> SecretError {
    SecretError::File {
        path: path.to_path_buf(),
        detail: detail.to_string(),
    }
}

#[cfg(test)]
mod tests;
