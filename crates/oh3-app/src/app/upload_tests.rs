//! The app and the website upload (ADR 0027): the settings it keeps and saves, the password loaded at start off the UI
//! thread, the configuration it sends the website thread, and the website's exit before the backups'. No test reaches
//! the keychain: the password load is a parameter.

use super::upload_wiring::{PasswordLoad, SavePassword};
use super::website_status::LastUpload;
use super::*;
use crate::pages::website::PasswordState;
use crate::test_support::test_harness;
use eframe::Storage as _;
use jiff::civil::date;
use oh3_ui::backup::Backups;
use oh3_ui::store::{PublicCalendarData, StoreEvent};
use oh3_ui::test_support::MemoryStorage;
use oh3_ui::website::{ExitWork, FakeWebsiteThread, UploadConfig, Website, WebsiteCommand};
use oh3_upload::secret::{SecretError, Where};
use oh3_upload::{HostKey, Password, Target};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";
const PASSWORD: &str = "geheim-123";
const DEADLINE: Duration = Duration::from_secs(10);

/// The upload on to `sftp.example.de:2222` as `oh3` into `kalender`, with the key trusted.
fn complete() -> UploadSettings {
    // Edited on a copy, as the tab will: the trusted key's field is private, so it can only be trusted for the
    // settings' own server.
    let mut settings = UploadSettings::default();
    settings.enabled = true;
    settings.host = "sftp.example.de".to_owned();
    settings.port = 2222;
    settings.user = "oh3".to_owned();
    settings.folder = "kalender".to_owned();
    settings.trust(HostKey::parse(KEY).unwrap());
    settings
}

/// [`complete()`] changed by `change`.
fn complete_but(change: impl FnOnce(&mut UploadSettings)) -> UploadSettings {
    let mut settings = complete();
    change(&mut settings);
    settings
}

fn config() -> UploadConfig {
    UploadConfig {
        target: Target {
            host: "sftp.example.de".to_owned(),
            port: 2222,
            user: "oh3".to_owned(),
            folder: "kalender".to_owned(),
        },
        password: Password::new(PASSWORD.to_owned()),
        trusted: Some(HostKey::parse(KEY).unwrap()),
    }
}

// The type of a load, which may fail.
#[allow(clippy::unnecessary_wraps)]
fn found() -> PasswordLoad {
    Ok(Some((Password::new(PASSWORD.to_owned()), Where::Keychain)))
}

fn dismissed() -> SecretError {
    SecretError::Keychain {
        detail: "prompt dismissed".to_owned(),
    }
}

/// A ready app on fakes with `settings`, and the fake website thread.
fn app(settings: UploadSettings) -> (OH3App, FakeWebsiteThread) {
    let (store, _worker) = Store::fake();
    let (website, thread) = Website::fake();
    let mut app = OH3App::with_website(store, website);
    app.upload.settings = settings;
    (app, thread)
}

/// Starts the load with `load` and waits for its notify.
fn loaded(app: &mut OH3App, load: impl FnOnce() -> PasswordLoad + Send + 'static) {
    let (signal, signals) = mpsc::channel();
    app.load_password(load, move || {
        let _ = signal.send(());
    });
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "the load's notify");
}

/// The upload commands the fake thread got.
fn set_uploads(thread: &FakeWebsiteThread) -> Vec<Option<UploadConfig>> {
    thread
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            WebsiteCommand::SetUpload(config) => Some(config),
            _ => None,
        })
        .collect()
}

#[test]
fn a_loaded_password_sends_the_upload_to_the_website_thread_with_the_next_frame() {
    let (mut app, thread) = app(complete());
    loaded(&mut app, found);
    assert_eq!(set_uploads(&thread), vec![], "not before a frame");
    let mut harness = test_harness(app);

    harness.run();

    assert_eq!(set_uploads(&thread), vec![Some(config())]);
    let upload = &harness.state().upload;
    assert_eq!(upload.password.as_ref().map(Password::expose), Some(PASSWORD));
    assert_eq!(upload.password_state, PasswordState::Known(Some(Where::Keychain)));
    assert!(upload.loading.is_none());
}

#[test]
fn no_stored_password_sends_no_upload_and_says_none_is_saved() {
    let (mut app, thread) = app(complete());
    loaded(&mut app, || Ok(None));
    let mut harness = test_harness(app);

    harness.run();

    assert_eq!(set_uploads(&thread), vec![None]);
    assert_eq!(harness.state().website.status.upload, Some(LastUpload::NoPassword));
    assert_eq!(harness.state().upload.password_state, PasswordState::Known(None));
}

#[test]
fn an_unreadable_password_sends_no_upload_and_says_why() {
    let (mut app, thread) = app(complete());
    loaded(&mut app, || Err(dismissed()));
    let mut harness = test_harness(app);

    harness.run();

    assert_eq!(set_uploads(&thread), vec![None]);
    assert_eq!(
        harness.state().website.status.upload,
        Some(LastUpload::PasswordUnreadable(dismissed()))
    );
}

#[test]
fn a_load_that_ends_without_an_answer_says_so_and_sends_no_upload() {
    let (mut app, thread) = app(complete());
    app.load_password(|| panic!("the keychain crashed"), || {});
    let mut harness = test_harness(app);

    let deadline = Instant::now() + DEADLINE;
    while harness.state().upload.loading.is_some() {
        assert!(Instant::now() < deadline, "the load's end was never taken in");
        harness.run();
    }

    assert_eq!(set_uploads(&thread), vec![None]);
    assert_eq!(
        harness.state().website.status.upload,
        Some(LastUpload::PasswordLoadEnded)
    );
}

#[rstest::rstest]
#[case::off(complete_but(|settings| settings.enabled = false))]
// No keychain prompt for settings that could not upload anyway.
#[case::incomplete(complete_but(|settings| settings.user = String::new()))]
fn with_the_upload_off_or_incomplete_no_password_is_loaded(#[case] settings: UploadSettings) {
    let (mut app, _thread) = app(settings);

    app.load_password(|| panic!("no load"), || {});

    assert!(app.upload.loading.is_none());
}

#[test]
fn the_password_is_loaded_off_the_ui_thread() {
    let (mut app, _thread) = app(complete());
    let (name, names) = mpsc::channel();

    app.load_password(
        move || {
            let _ = name.send(std::thread::current().name().map(str::to_owned));
            Ok(None)
        },
        || {},
    );

    assert_eq!(names.recv_timeout(DEADLINE), Ok(Some("oh3-secret".to_owned())));
}

#[rstest::rstest]
#[case::off(complete_but(|settings| settings.enabled = false), true)]
#[case::no_host(complete_but(|settings| settings.host = " ".to_owned()), true)]
#[case::no_password(complete(), false)]
fn an_upload_that_cannot_run_is_sent_as_none_and_shown_off(#[case] settings: UploadSettings, #[case] password: bool) {
    let (mut app, thread) = app(settings);
    app.upload.password = password.then(|| Password::new(PASSWORD.to_owned()));

    app.send_upload_config();

    assert_eq!(set_uploads(&thread), vec![None]);
    assert_eq!(app.website.status.upload, Some(LastUpload::Off));
}

#[test]
fn a_complete_upload_is_sent_and_leaves_the_status() {
    let (mut app, thread) = app(complete());
    app.upload.password = Some(Password::new(PASSWORD.to_owned()));

    app.send_upload_config();

    assert_eq!(set_uploads(&thread), vec![Some(config())]);
    assert_eq!(app.website.status.upload, None);
}

#[test]
fn no_debug_of_the_app_shows_the_password() {
    let (mut app, _thread) = app(complete());
    app.upload.password = Some(Password::new(PASSWORD.to_owned()));
    app.send_upload_config();

    let shown = format!("{app:?}");

    assert!(!shown.contains(PASSWORD));
    assert!(shown.contains("sftp.example.de"), "the settings are in it");
}

#[test]
fn the_upload_settings_are_read_in_the_constructor() {
    let mut storage = MemoryStorage::default();
    complete().save(&mut storage);

    let app = OH3App::new(
        Startup::Failed(oh3_storage::StorageError::NoDataDir),
        Settings::default(),
        BackupSettings::default(),
        Some(&storage),
        Language::German,
        || {},
    );

    assert_eq!(app.upload.settings, complete());
}

/// The data folder the fake load [`the_folder_noted()`] was handed (each test runs in a process of its own).
static LOADED_FROM: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// A fake load that notes the data folder it was handed and finds no password, so nothing would go up at the exit.
// The type of `LoadPassword`.
#[allow(clippy::unnecessary_wraps)]
fn the_folder_noted(data_dir: std::path::PathBuf) -> PasswordLoad {
    *LOADED_FROM.lock().unwrap() = Some(data_dir);
    Ok(None)
}

/// The data folder the fake save [`the_folder_noted_for_save()`] was made for.
static SAVED_TO: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// A fake [`SavePassword`] for a data folder, which it notes; the password goes nowhere.
fn the_folder_noted_for_save(data_dir: std::path::PathBuf) -> SavePassword {
    *SAVED_TO.lock().unwrap() = Some(data_dir);
    std::sync::Arc::new(|_| Ok(Where::File))
}

#[test]
fn a_ready_app_saves_the_password_in_its_data_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let db = oh3_storage::Database::open_in(tmp.path()).unwrap();
    let app = OH3App::new_with(
        Startup::Ready(db),
        (Settings::default(), BackupSettings::default(), None),
        Language::German,
        || {},
        (the_folder_noted, the_folder_noted_for_save),
    );

    assert_eq!(SAVED_TO.lock().unwrap().as_deref(), Some(tmp.path()));
    drop(app);
}

#[test]
fn a_ready_app_with_the_upload_on_loads_the_password_of_its_data_folder_at_start() {
    let tmp = tempfile::tempdir().unwrap();
    let db = oh3_storage::Database::open_in(tmp.path()).unwrap();
    let mut storage = MemoryStorage::default();
    complete().save(&mut storage);
    let app = OH3App::new_with(
        Startup::Ready(db),
        (Settings::default(), BackupSettings::default(), Some(&storage)),
        Language::German,
        || {},
        (the_folder_noted, the_folder_noted_for_save),
    );
    let mut harness = test_harness(app);

    let deadline = Instant::now() + DEADLINE;
    while LOADED_FROM.lock().unwrap().is_none() || harness.state().upload.loading.is_some() {
        assert!(Instant::now() < deadline, "the password was never loaded");
        harness.run();
    }

    assert_eq!(LOADED_FROM.lock().unwrap().as_deref(), Some(tmp.path()));
    assert_eq!(harness.state().website.status.upload, Some(LastUpload::NoPassword));
}

#[test]
fn the_upload_settings_are_saved_with_the_app() {
    let (mut app, _thread) = app(complete());
    let mut storage = MemoryStorage::default();

    eframe::App::save(&mut app, &mut storage);

    assert_eq!(storage.get_string("website_upload").as_deref(), Some("on"));
    assert_eq!(UploadSettings::load(Some(&storage)), complete());
}

/// One studio and nothing booked.
fn data() -> PublicCalendarData {
    PublicCalendarData {
        first: date(2026, 12, 20),
        last: date(2026, 12, 20),
        studios: vec![oh3_ui::test_support::studio(1, "Studio 1")],
        types: Vec::new(),
        entries: Vec::new(),
        statuses: std::collections::HashMap::new(),
        planning: oh3_core::Planning::default(),
    }
}

#[test]
fn at_exit_the_website_reads_its_data_from_the_store_before_the_backups_end_it() {
    let (store, worker) = Store::fake();
    let (website, thread) = Website::fake();
    let (backups, _backup_thread) = Backups::fake();
    let mut app = OH3App::with_website(store, website);
    app.backups = Some(backups);
    thread.answer_exit_with(ExitWork::Data(date(2026, 12, 20)));
    // The storage worker's answer to the read at exit, there before it is asked for.
    worker.emit(StoreEvent::PublicCalendar(Ok(data())));

    drop(app);

    assert!(worker.commands().contains(&StoreCommand::PublicCalendar {
        today: date(2026, 12, 20)
    }));
    assert!(matches!(
        thread.commands().as_slice(),
        [WebsiteCommand::Exit { .. }, WebsiteCommand::Answer(Ok(answered))] if *answered == data()
    ));
}

#[test]
fn at_exit_during_a_restore_the_website_gets_no_data() {
    let (store, worker) = Store::fake();
    let (website, thread) = Website::fake();
    let mut app = OH3App::with_website(store, website);
    app.state = State::Restoring;
    thread.answer_exit_with(ExitWork::Data(date(2026, 12, 20)));

    drop(app);

    assert_eq!(worker.commands(), vec![]);
    assert!(matches!(thread.commands().as_slice(), [WebsiteCommand::Exit { .. }]));
}

#[test]
fn a_restore_keeps_the_upload_settings_the_trusted_key_the_password_and_a_running_load() {
    use super::restore_tests::{FILE, confirm, done};
    let (mut harness, _worker, thread) = super::restore_tests::app();
    let (release, gate) = mpsc::channel::<()>();
    let app = harness.state_mut();
    app.upload.settings = complete();
    app.upload.password = Some(Password::new(PASSWORD.to_owned()));
    app.load_password(
        move || {
            let _ = gate.recv();
            Ok(Some((Password::new("neu-456".to_owned()), Where::File)))
        },
        || {},
    );
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, _new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();

    let upload = &harness.state().upload;
    assert_eq!(upload.settings, complete());
    assert_eq!(upload.settings.trusted(), Some(&HostKey::parse(KEY).unwrap()));
    assert_eq!(upload.password.as_ref().map(Password::expose), Some(PASSWORD));
    release.send(()).unwrap();
    let deadline = Instant::now() + DEADLINE;
    while harness.state().upload.password_state == PasswordState::Loading {
        assert!(Instant::now() < deadline, "the running load's answer never arrived");
        harness.run();
    }
    assert_eq!(
        harness.state().upload.password.as_ref().map(Password::expose),
        Some("neu-456")
    );
}

#[test]
fn a_new_upload_config_starts_a_new_run_of_upload_failures() {
    let (mut app, _thread) = app(complete());
    app.upload.password = Some(Password::new(PASSWORD.to_owned()));
    let failed = |error| oh3_ui::website::WebsiteEvent::UploadFailed {
        at: date(2026, 12, 20).at(14, 0, 0, 0).in_tz("Europe/Berlin").unwrap(),
        error,
        manual: false,
    };
    let key = Box::new(HostKey::parse(KEY).unwrap());
    assert!(
        app.website
            .status
            .apply(failed(oh3_upload::UploadError::KeyUnknown(key)))
            .is_some(),
        "setup"
    );

    app.send_upload_config();

    assert_eq!(
        app.website.status.apply(failed(oh3_upload::UploadError::LoginRefused)),
        Some(oh3_ui::store::Failure::new(
            oh3_ui::store::FailureKind::WebsiteUpload,
            oh3_upload::UploadError::LoginRefused
        ))
    );
}
