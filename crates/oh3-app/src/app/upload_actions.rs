//! What the Website tab's upload section asks of the app (ADR 0027): saving the settings and the password, testing the
//! connection and trusting a host key. The slow parts run on threads of their own; their answers are taken in with a
//! frame.

use std::sync::{Arc, mpsc};

use oh3_ui::settings::UploadSettings;
use oh3_upload::secret::{SecretError, Where};
use oh3_upload::{HostKey, Password, TestOutcome, UploadError};

use super::OH3App;
use super::upload_wiring::UploadParts;
use super::website_status::WebsiteStatus;
use crate::pages::website::{
    PasswordState, PendingTrust, SaveState, TestResult, TestState, TestedServer, UploadRequest, UploadView,
};

/// A password save that runs: its answer and the password it stores.
pub(super) struct Saving {
    pub(super) answer: mpsc::Receiver<Result<Where, SecretError>>,
    pub(super) password: Password,
}

/// A connection test that runs: the server it tests and its answer.
pub(super) struct Testing {
    pub(super) server: TestedServer,
    pub(super) answer: mpsc::Receiver<Result<TestOutcome, UploadError>>,
}

/// What the upload section reads; fields, not the app, so that the page's context can hold it beside its `&mut` ones.
pub(super) fn upload_view<'a>(upload: &'a UploadParts, status: &'a WebsiteStatus) -> UploadView<'a> {
    UploadView {
        settings: &upload.settings,
        password: upload.password_state,
        save: &upload.save,
        test: &upload.test,
        last_upload: status.upload.as_ref(),
        pending_trust: upload.pending_trust.as_ref(),
    }
}

impl OH3App {
    /// What the upload section reads.
    #[cfg(test)]
    pub(crate) fn upload_view(&self) -> UploadView<'_> {
        upload_view(&self.upload, &self.website.status)
    }

    /// Does what the page asked of the upload, if anything; the threads' answers wake the window with a repaint.
    pub(super) fn apply_page_upload_request(&mut self, request: Option<UploadRequest>, ctx: &egui::Context) {
        if let Some(request) = request {
            let ctx = ctx.clone();
            self.apply_upload_request(request, move || ctx.request_repaint());
        }
    }

    /// Does what the tab asked; `notify` is called by the threads it starts when their answer is there.
    pub(super) fn apply_upload_request(&mut self, request: UploadRequest, notify: impl Fn() + Send + 'static) {
        match request {
            UploadRequest::Save { settings, password } => self.save_upload(settings, password, notify),
            UploadRequest::Test { settings, password } => self.test_upload(&settings, password, notify),
            UploadRequest::Trust { key, host, port } => self.trust_upload(key, &host, port),
            UploadRequest::ClearTest => self.clear_test_result(),
            UploadRequest::LoadPassword => self.load_password_for_form(notify),
        }
    }

    /// Takes in the answers of the save and the test once they came.
    pub(super) fn apply_upload_answers(&mut self) {
        self.apply_save_answer();
        self.apply_test_answer();
    }

    /// Keeps `settings`; a typed `password` is stored first on a thread of its own, and the website thread gets the
    /// configuration after that. One save at a time.
    fn save_upload(
        &mut self,
        settings: UploadSettings,
        password: Option<Password>,
        notify: impl Fn() + Send + 'static,
    ) {
        if self.upload.saving.is_some() {
            return;
        }
        self.upload.settings = settings;
        self.upload.settings.forget_foreign_key();
        self.apply_pending_trust();
        self.clear_test_result();
        let Some(password) = password else {
            self.upload.save = SaveState::Idle;
            self.send_upload_config();
            self.load_missing_password(notify);
            return;
        };
        let (answer, answers) = mpsc::channel();
        let save = Arc::clone(&self.upload.save_password);
        let stored = password.clone();
        let spawned = std::thread::Builder::new()
            .name("oh3-secret-save".to_owned())
            .spawn(move || {
                // The app may be gone meanwhile.
                let _ = answer.send(save(stored));
                notify();
            });
        match spawned {
            Ok(_) => {
                self.upload.save = SaveState::Saving;
                self.upload.saving = Some(Saving {
                    answer: answers,
                    password,
                });
            }
            Err(err) => {
                tracing::error!(%err, "cannot start the password save");
                self.upload.save = SaveState::NotDone(format!("cannot start the save: {err}"));
                self.send_upload_config();
            }
        }
    }

    /// Starts the password load again when the upload is on and no password is in memory: it was off or incomplete at
    /// start, so nothing was loaded. Its answer sends the configuration, as at start.
    fn load_missing_password(&mut self, notify: impl Fn() + Send + 'static) {
        if self.upload.password.is_some() || self.upload.loading.is_some() {
            return;
        }
        let load = Arc::clone(&self.upload.load);
        self.load_password(move || load(), notify);
    }

    /// A key trusted for the saved server's `host:port` that is waiting, as the save of that server applies it.
    fn apply_pending_trust(&mut self) {
        let settings = &mut self.upload.settings;
        let waits = self
            .upload
            .pending_trust
            .as_ref()
            .is_some_and(|pending| is_server(settings, &pending.host, pending.port));
        if waits && let Some(pending) = self.upload.pending_trust.take() {
            settings.trust(pending.key);
        }
    }

    /// Takes in the password save's answer: the password is in memory and the website thread gets the configuration;
    /// when it failed, the old password stays, and the thread gets the configuration of the saved settings with it.
    fn apply_save_answer(&mut self) {
        let Some(saving) = &self.upload.saving else {
            return;
        };
        let answer = match saving.answer.try_recv() {
            Ok(answer) => Some(answer),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let Some(Saving { password, .. }) = self.upload.saving.take() else {
            return;
        };
        match answer {
            Some(Ok(place)) => {
                // The password just saved is newer than one a start-up load may still bring.
                self.upload.loading = None;
                self.upload.password = Some(password);
                self.upload.password_state = PasswordState::Known(Some(place));
                self.upload.save = SaveState::Saved;
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "the upload password cannot be stored");
                self.upload.save = SaveState::Failed(error);
            }
            None => {
                tracing::error!("the password save ended without an answer");
                self.upload.save = SaveState::NotDone("the save ended without an answer".to_owned());
            }
        }
        self.send_upload_config();
    }

    /// Tests the connection with the fields as they stand and the typed password, else the one in memory, on a thread
    /// of its own; without any password the result is "no password" at once. One test at a time.
    fn test_upload(
        &mut self,
        settings: &UploadSettings,
        password: Option<Password>,
        notify: impl Fn() + Send + 'static,
    ) {
        if matches!(self.upload.test, TestState::Running) {
            return;
        }
        let target = settings.target();
        let server = TestedServer {
            host: target.host.clone(),
            port: target.port,
        };
        let Some(password) = password.or_else(|| self.upload.password.clone()) else {
            self.upload.test = TestState::Done(server, TestResult::NoPassword);
            return;
        };
        let trusted = self.trusted_for(&target.host, target.port);
        let (answer, answers) = mpsc::channel();
        let test = Arc::clone(&self.upload.test_connection);
        let spawned = std::thread::Builder::new()
            .name("oh3-upload-test".to_owned())
            .spawn(move || {
                let _ = answer.send(test(target, password, trusted));
                notify();
            });
        match spawned {
            Ok(_) => {
                self.upload.test = TestState::Running;
                self.upload.testing = Some(Testing {
                    server,
                    answer: answers,
                });
            }
            Err(err) => {
                tracing::error!(%err, "cannot start the connection test");
                self.upload.test = TestState::Done(
                    server,
                    TestResult::Failed(UploadError::Other {
                        detail: format!("cannot start the test: {err}"),
                    }),
                );
            }
        }
    }

    /// The key trusted for `host`:`port`: the saved settings', else the pending one.
    fn trusted_for(&self, host: &str, port: u16) -> Option<HostKey> {
        let saved = &self.upload.settings;
        if is_server(saved, host, port) {
            return saved.trusted().cloned();
        }
        let pending = self.upload.pending_trust.as_ref()?;
        (pending.host.trim() == host.trim() && pending.port == port).then(|| pending.key.clone())
    }

    /// Takes in the test's answer.
    fn apply_test_answer(&mut self) {
        let Some(testing) = &self.upload.testing else {
            return;
        };
        let result = match testing.answer.try_recv() {
            Ok(Ok(outcome)) => TestResult::Reached(outcome),
            Ok(Err(error)) => TestResult::Failed(error),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                tracing::error!("the connection test ended without an answer");
                TestResult::Failed(UploadError::Other {
                    detail: "the test ended without an answer".to_owned(),
                })
            }
        };
        let Some(Testing { server, .. }) = self.upload.testing.take() else {
            return;
        };
        self.upload.test = TestState::Done(server, result);
    }

    /// Trusts `key` for `host`:`port`: for the saved server it is saved with the settings and sent to the website
    /// thread (which clears its stop); for another it is kept pending, for the save and the tests of that server.
    fn trust_upload(&mut self, key: HostKey, host: &str, port: u16) {
        if is_server(&self.upload.settings, host, port) {
            self.upload.settings.trust(key);
            self.send_upload_config();
        } else {
            self.upload.pending_trust = Some(PendingTrust {
                key,
                host: host.to_owned(),
                port,
            });
        }
        self.clear_test_result();
    }

    /// Clears a finished test's result, so that the user can test again; a running test goes on.
    fn clear_test_result(&mut self) {
        if matches!(self.upload.test, TestState::Done(..)) {
            self.upload.test = TestState::Idle;
        }
    }
}

/// Whether `settings` are for the server `host`:`port`.
fn is_server(settings: &UploadSettings, host: &str, port: u16) -> bool {
    settings.host.trim() == host.trim() && settings.port == port
}
