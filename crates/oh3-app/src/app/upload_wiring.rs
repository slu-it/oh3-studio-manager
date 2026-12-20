//! The app's side of the website upload (ADR 0027): the saved settings, the password loaded once at start on a thread
//! of its own, and the configuration the website thread uploads with.

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use oh3_ui::settings::UploadSettings;
use oh3_ui::website::UploadConfig;
use oh3_upload::secret::{SecretError, SecretStore, Where};
use oh3_upload::{HostKey, Password, Target, TestOutcome, UploadError};

use super::OH3App;
use crate::pages::website::{PasswordState, PendingTrust, SaveState, TestState};

/// What a password load gives: the password and where it was found, none stored, or why it could not be read.
pub(super) type PasswordLoad = Result<Option<(Password, Where)>, SecretError>;

/// Loads the password of a data folder; the real one is [`load_from_keychain()`], tests pass their own.
pub(super) type LoadPassword = fn(PathBuf) -> PasswordLoad;

/// Stores a password; the real one is [`save_to_keychain()`], tests pass their own. Blocks (D-Bus, a macOS prompt).
pub(super) type SavePassword = Arc<dyn Fn(Password) -> Result<Where, SecretError> + Send + Sync>;

/// Tests a connection with a target, a password and the trusted key; the real one is
/// [`oh3_upload::test_connection()`], tests pass their own. Blocks (network).
pub(super) type TestConnection =
    Arc<dyn Fn(Target, Password, Option<HostKey>) -> Result<TestOutcome, UploadError> + Send + Sync>;

/// The password load of a data folder as the app repeats it after a save (the folder is in it).
pub(super) type LoadFn = Arc<dyn Fn() -> PasswordLoad + Send + Sync>;

/// What the app keeps of the upload: the settings, the password in memory, the load that runs and what the tab's
/// requests set going (ADR 0027).
pub(super) struct UploadParts {
    pub(super) settings: UploadSettings,
    /// The stored password, once loaded; its `Debug` is `***`.
    pub(super) password: Option<Password>,
    /// What is known of the stored password, for the tab.
    pub(super) password_state: PasswordState,
    /// The password load that runs, until its answer came.
    pub(super) loading: Option<mpsc::Receiver<PasswordLoad>>,
    /// The password load as the start does it, for a save that finds none in memory.
    pub(super) load: LoadFn,
    pub(super) save_password: SavePassword,
    pub(super) test_connection: TestConnection,
    /// The password save that runs, until its answer came.
    pub(super) saving: Option<super::upload_actions::Saving>,
    pub(super) save: SaveState,
    /// The connection test that runs, until its answer came.
    pub(super) testing: Option<super::upload_actions::Testing>,
    pub(super) test: TestState,
    /// A key trusted for a server that is not the saved one yet.
    pub(super) pending_trust: Option<PendingTrust>,
}

impl Default for UploadParts {
    /// No data folder to store a password in, and the real connection test.
    fn default() -> Self {
        Self {
            settings: UploadSettings::default(),
            password: None,
            password_state: PasswordState::Unknown,
            loading: None,
            load: Arc::new(|| Ok(None)),
            save_password: Arc::new(|_| {
                Err(SecretError::File {
                    path: PathBuf::new(),
                    detail: "no data folder".to_owned(),
                })
            }),
            test_connection: Arc::new(|target, password, trusted| {
                oh3_upload::test_connection(&target, &password, trusted.as_ref())
            }),
            saving: None,
            save: SaveState::default(),
            testing: None,
            test: TestState::default(),
            pending_trust: None,
        }
    }
}

// By hand: the injected functions have no `Debug`.
impl fmt::Debug for UploadParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadParts")
            .field("settings", &self.settings)
            .field("password", &self.password)
            .field("password_state", &self.password_state)
            .field("save", &self.save)
            .field("test", &self.test)
            .field("pending_trust", &self.pending_trust)
            .finish_non_exhaustive()
    }
}

/// The real [`SavePassword`]: the keychain, else the file in `data_dir`.
pub(super) fn save_to_keychain(data_dir: PathBuf) -> SavePassword {
    Arc::new(move |password| SecretStore::new(data_dir.clone()).save(&password))
}

/// The real [`LoadPassword`]: the keychain, else the file in `data_dir`. Blocks (D-Bus, a macOS prompt).
pub(super) fn load_from_keychain(data_dir: PathBuf) -> PasswordLoad {
    SecretStore::new(data_dir).load()
}

impl OH3App {
    /// Sets the password's store to the data folder `data_dir`, with `load` and `save` for it, and loads the password
    /// as the start does ([`OH3App::load_password()`]).
    pub(super) fn start_password_store(
        &mut self,
        data_dir: PathBuf,
        (load, save): (LoadPassword, fn(PathBuf) -> SavePassword),
        notify: impl Fn() + Send + 'static,
    ) {
        self.upload.save_password = save(data_dir.clone());
        self.upload.load = Arc::new(move || load(data_dir.clone()));
        let load = Arc::clone(&self.upload.load);
        self.load_password(move || load(), notify);
    }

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
        self.start_load(load, notify);
    }

    /// Starts the password load on a thread of its own, whatever the saved settings say.
    fn start_load(&mut self, load: impl FnOnce() -> PasswordLoad + Send + 'static, notify: impl Fn() + Send + 'static) {
        let (answer, loading) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("oh3-secret".to_owned())
            .spawn(move || {
                // The app may be gone meanwhile.
                let _ = answer.send(load());
                notify();
            });
        match spawned {
            Ok(_) => {
                self.upload.loading = Some(loading);
                self.upload.password_state = PasswordState::Loading;
            }
            Err(err) => tracing::error!(%err, "cannot start the password load; no uploads"),
        }
    }

    /// The tab shows the form with the upload ticked and does not know the password: loads it, though the saved upload
    /// may be off (the user is looking at the form, so a keychain prompt is theirs). Ignored when the password is
    /// known or a load runs (the state says both).
    pub(super) fn load_password_for_form(&mut self, notify: impl Fn() + Send + 'static) {
        if self.upload.password_state != PasswordState::Unknown {
            return;
        }
        let load = Arc::clone(&self.upload.load);
        self.start_load(move || load(), notify);
    }

    /// Takes in the password load's answer once it came. With the saved upload on and complete it sends the website
    /// thread its upload configuration; with it off, the answer only sets what the tab knows. An unreadable password,
    /// or a load that ended without an answer (its thread panicked), is the upload status, and nothing goes up; the
    /// tab then knows "none stored", which lets the user type one, and does not ask again.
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
                self.upload.password_state = PasswordState::Known(place);
                if self.upload.settings.enabled && self.upload.settings.is_complete() {
                    self.send_upload_config();
                }
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "the upload password cannot be read; no uploads");
                self.upload.password_state = PasswordState::Known(None);
                self.website.status.password_unreadable(error);
                self.set_upload(None);
            }
            None => {
                tracing::error!("the password load ended without an answer; no uploads");
                self.upload.password_state = PasswordState::Known(None);
                self.website.status.password_load_ended();
                self.set_upload(None);
            }
        }
    }

    /// Sends the website thread the configuration it uploads with from the saved settings and the password in memory;
    /// none, and the upload status off (or "no password saved"), when the upload is off, incomplete or has no password. A configuration starts a
    /// new run of upload failures, as the thread forgets its stop: its first failure reaches the banner again. Also
    /// after a save or after trusting a key (the tab, P4a).
    pub(crate) fn send_upload_config(&mut self) {
        let config = self.upload_config();
        if config.is_some() {
            self.website.status.config_sent();
        } else if self.no_password_is_stored() {
            self.website.status.no_password();
        } else {
            self.website.status.upload_off();
        }
        self.set_upload(config);
    }

    /// Whether the saved upload is on and complete and the load found no password: nothing can go up, and the tab says so.
    fn no_password_is_stored(&self) -> bool {
        let settings = &self.upload.settings;
        settings.enabled && settings.is_complete() && self.upload.password_state == PasswordState::Known(None)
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
