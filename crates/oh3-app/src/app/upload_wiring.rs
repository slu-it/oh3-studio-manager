//! The app's side of the website upload (ADR 0027): the saved settings, the password loaded once at start on a thread
//! of its own, and the configuration the website thread uploads with.

use std::path::PathBuf;
use std::sync::mpsc;

use oh3_ui::settings::UploadSettings;
use oh3_ui::website::UploadConfig;
use oh3_upload::Password;
use oh3_upload::secret::{SecretError, SecretStore, Where};

use super::OH3App;

/// What a password load gives: the password and where it was found, none stored, or why it could not be read.
pub(super) type PasswordLoad = Result<Option<(Password, Where)>, SecretError>;

/// Loads the password of a data folder; the real one is [`load_from_keychain()`], tests pass their own.
pub(super) type LoadPassword = fn(PathBuf) -> PasswordLoad;

/// What the app keeps of the upload: the settings, the password in memory and the load that runs.
#[derive(Debug, Default)]
pub(super) struct UploadParts {
    pub(super) settings: UploadSettings,
    /// The stored password, once loaded; its `Debug` is `***`.
    pub(super) password: Option<Password>,
    /// Where the stored password was found, for the tab's note on the file.
    pub(super) place: Option<Where>,
    /// The password load that runs, until its answer came.
    pub(super) loading: Option<mpsc::Receiver<PasswordLoad>>,
}

/// The real [`LoadPassword`]: the keychain, else the file in `data_dir`. Blocks (D-Bus, a macOS prompt).
pub(super) fn load_from_keychain(data_dir: PathBuf) -> PasswordLoad {
    SecretStore::new(data_dir).load()
}

impl OH3App {
    /// Loads the password on a thread of its own if the upload is on and its settings complete (no keychain prompt for
    /// settings that could not upload anyway), as `load` may block; its answer reaches the app with a frame, which
    /// `notify` asks for.
    pub(super) fn load_password(
        &mut self,
        load: impl FnOnce() -> PasswordLoad + Send + 'static,
        notify: impl Fn() + Send + 'static,
    ) {
        if !(self.upload.settings.enabled && self.upload.settings.is_complete()) {
            return;
        }
        let (answer, loading) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("oh3-secret".to_owned())
            .spawn(move || {
                // The app may be gone meanwhile.
                let _ = answer.send(load());
                notify();
            });
        match spawned {
            Ok(_) => self.upload.loading = Some(loading),
            Err(err) => tracing::error!(%err, "cannot start the password load; no uploads"),
        }
    }

    /// Takes in the password load's answer once it came and sends the website thread its upload configuration; an
    /// unreadable password, or a load that ended without an answer (its thread panicked), is the upload status, and
    /// nothing goes up.
    pub(super) fn apply_password_load(&mut self) {
        let Some(loading) = &self.upload.loading else {
            return;
        };
        let answer = match loading.try_recv() {
            Ok(answer) => Some(answer),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        self.upload.loading = None;
        match answer {
            Some(Ok(found)) => {
                let (password, place) = found.unzip();
                self.upload.password = password;
                self.upload.place = place;
                self.send_upload_config();
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "the upload password cannot be read; no uploads");
                self.website.status.password_unreadable(error);
                self.set_upload(None);
            }
            None => {
                tracing::error!("the password load ended without an answer; no uploads");
                self.website.status.password_load_ended();
                self.set_upload(None);
            }
        }
    }

    /// Sends the website thread the configuration it uploads with from the saved settings and the password in memory;
    /// none, and the upload status off, when the upload is off, incomplete or has no password. A configuration starts a
    /// new run of upload failures, as the thread forgets its stop: its first failure reaches the banner again. Also
    /// after a save or after trusting a key (the tab, P4a).
    pub(crate) fn send_upload_config(&mut self) {
        let config = self.upload_config();
        if config.is_none() {
            self.website.status.upload_off();
        } else {
            self.website.status.upload_failing = false;
        }
        self.set_upload(config);
    }

    /// The configuration of the saved settings and the password, if the upload can run.
    fn upload_config(&self) -> Option<UploadConfig> {
        let settings = &self.upload.settings;
        let password = self.upload.password.clone()?;
        (settings.enabled && settings.is_complete()).then(|| UploadConfig {
            target: settings.target(),
            password,
            trusted: settings.trusted().cloned(),
        })
    }

    /// Hands `config` to the website thread; without one (no database) it is dropped.
    fn set_upload(&self, config: Option<UploadConfig>) {
        if let Some(website) = &self.website.thread {
            website.set_upload(config);
        }
    }
}
