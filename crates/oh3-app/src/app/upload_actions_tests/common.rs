//! What the tests of the upload actions share: the fakes, which can be held until a test releases them, the
//! settings and the app they run on.

use super::super::upload_wiring::{SavePassword, TestConnection};
use super::super::*;
use crate::pages::website::{PasswordState, TestState, TestedServer, UploadRequest};
use oh3_ui::website::{FakeWebsiteThread, UploadConfig, Website, WebsiteCommand};
use oh3_upload::secret::{SecretError, Where};
use oh3_upload::{HostKey, Password, Target, TestOutcome, UploadError};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

pub(super) const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";
pub(super) const OTHER_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okmVCURHqvLpNu";
pub(super) const OLD: &str = "alt-123";
pub(super) const NEW: &str = "neu-456";
pub(super) const SECRET: &str = "hunter2-secret";
pub(super) const DEADLINE: Duration = Duration::from_secs(10);

/// A door the fake waits at until a test opens it.
pub(super) struct Gate {
    open: Mutex<bool>,
    opened: Condvar,
}

impl Gate {
    pub(super) fn new(open: bool) -> Arc<Self> {
        Arc::new(Self {
            open: Mutex::new(open),
            opened: Condvar::new(),
        })
    }

    pub(super) fn open(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }

    pub(super) fn pass(&self) {
        let open = self.open.lock().unwrap();
        let (_open, timeout) = self.opened.wait_timeout_while(open, DEADLINE, |open| !*open).unwrap();
        assert!(!timeout.timed_out(), "the gate was never opened");
    }
}

/// A [`SavePassword`] that answers `result` once `gate` is open and records the passwords it was given. Like the real
/// one, it blocks, and it never sees more than the password.
pub(super) fn saver(
    result: fn() -> Result<Where, SecretError>,
    gate: &Arc<Gate>,
) -> (SavePassword, Arc<Mutex<Vec<String>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (record, gate) = (Arc::clone(&calls), Arc::clone(gate));
    let save: SavePassword = Arc::new(move |password| {
        record.lock().unwrap().push(password.expose().to_owned());
        gate.pass();
        result()
    });
    (save, calls)
}

/// What a connection test was asked: target, password, trusted key and the name of the thread it ran on.
pub(super) type Asked = (Target, String, Option<HostKey>, Option<String>);

/// A [`TestConnection`] that answers `result` once `gate` is open and records what it was asked.
pub(super) fn tester(
    result: fn() -> Result<TestOutcome, UploadError>,
    gate: &Arc<Gate>,
) -> (TestConnection, Arc<Mutex<Vec<Asked>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (record, gate) = (Arc::clone(&calls), Arc::clone(gate));
    let test: TestConnection = Arc::new(move |target, password, trusted| {
        let thread = std::thread::current().name().map(str::to_owned);
        record
            .lock()
            .unwrap()
            .push((target, password.expose().to_owned(), trusted, thread));
        gate.pass();
        result()
    });
    (test, calls)
}

#[allow(clippy::unnecessary_wraps)]
pub(super) fn kept_in_keychain() -> Result<Where, SecretError> {
    Ok(Where::Keychain)
}

pub(super) fn dismissed() -> SecretError {
    SecretError::Keychain {
        detail: "prompt dismissed".to_owned(),
    }
}

pub(super) fn refused() -> Result<Where, SecretError> {
    Err(dismissed())
}

#[allow(clippy::unnecessary_wraps)]
pub(super) fn writable() -> Result<TestOutcome, UploadError> {
    Ok(TestOutcome::Writable)
}

pub(super) fn key(line: &str) -> HostKey {
    HostKey::parse(line).unwrap()
}

/// The upload on to `sftp.example.de:2222` as `oh3` into `kalender`, with [`KEY`] trusted.
pub(super) fn trusted_settings() -> UploadSettings {
    let mut settings = untrusted_settings();
    settings.trust(key(KEY));
    settings
}

pub(super) fn untrusted_settings() -> UploadSettings {
    let mut settings = UploadSettings::default();
    settings.enabled = true;
    settings.host = "sftp.example.de".to_owned();
    settings.port = 2222;
    settings.user = "oh3".to_owned();
    settings.folder = "kalender".to_owned();
    settings
}

/// `settings` changed by `change`, as the tab's copy of them is.
pub(super) fn but(mut settings: UploadSettings, change: impl FnOnce(&mut UploadSettings)) -> UploadSettings {
    change(&mut settings);
    settings
}

pub(super) fn config(password: &str, trusted: bool) -> UploadConfig {
    UploadConfig {
        target: Target {
            host: "sftp.example.de".to_owned(),
            port: 2222,
            user: "oh3".to_owned(),
            folder: "kalender".to_owned(),
        },
        password: Password::new(password.to_owned()),
        trusted: trusted.then(|| key(KEY)),
    }
}

/// A ready app on fakes with the saved `settings`, the password `stored` in memory (in the keychain), and the fake
/// website thread.
pub(super) fn app(settings: UploadSettings, stored: Option<&str>) -> (OH3App, FakeWebsiteThread) {
    let (store, _worker) = Store::fake();
    let (website, thread) = Website::fake();
    let mut app = OH3App::with_website(store, website);
    app.upload.settings = settings;
    app.upload.password = stored.map(|text| Password::new(text.to_owned()));
    if stored.is_some() {
        app.upload.password_state = PasswordState::Known(Some(Where::Keychain));
    }
    (app, thread)
}

pub(super) fn set_uploads(thread: &FakeWebsiteThread) -> Vec<Option<UploadConfig>> {
    thread
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            WebsiteCommand::SetUpload(config) => Some(config),
            _ => None,
        })
        .collect()
}

/// Hands `request` to the app; the signal of a thread's answer comes on the returned channel.
pub(super) fn ask(app: &mut OH3App, request: UploadRequest) -> mpsc::Receiver<()> {
    let (signal, signals) = mpsc::channel();
    app.apply_upload_request(request, move || {
        let _ = signal.send(());
    });
    signals
}

/// Waits for a thread's answer and takes it in, as the next frame does.
pub(super) fn answered(app: &mut OH3App, signals: &mpsc::Receiver<()>) {
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "the thread's notify");
    app.apply_upload_answers();
}

pub(super) fn save(settings: UploadSettings, password: Option<&str>) -> UploadRequest {
    UploadRequest::Save {
        settings,
        password: password.map(|text| Password::new(text.to_owned())),
    }
}

pub(super) fn test(settings: UploadSettings, password: Option<&str>) -> UploadRequest {
    UploadRequest::Test {
        settings,
        password: password.map(|text| Password::new(text.to_owned())),
    }
}

pub(super) fn memory(app: &OH3App) -> Option<&str> {
    app.upload.password.as_ref().map(Password::expose)
}

/// Takes in answers until `done` holds, for a thread that gives none (it panicked): nothing wakes the window then.
pub(super) fn settled(app: &mut OH3App, done: impl Fn(&OH3App) -> bool) {
    let deadline = std::time::Instant::now() + DEADLINE;
    while !done(app) {
        assert!(std::time::Instant::now() < deadline, "the thread's end was never seen");
        app.apply_upload_answers();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The test state without the server: `Idle`, `Running` or `Done(<result>)`.
pub(super) fn outcome(state: &TestState) -> String {
    match state {
        TestState::Idle => "Idle".to_owned(),
        TestState::Running => "Running".to_owned(),
        TestState::Done(_, result) => format!("Done({result:?})"),
    }
}

/// The server of [`trusted_settings()`], as a test of it names it.
pub(super) fn sftp() -> TestedServer {
    TestedServer {
        host: "sftp.example.de".to_owned(),
        port: 2222,
    }
}

/// The `Debug` text of a state, which shows every field (the errors are no `PartialEq`).
pub(super) fn shown(state: &impl std::fmt::Debug) -> String {
    format!("{state:?}")
}
