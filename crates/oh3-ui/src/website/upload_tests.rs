//! The website thread's uploads (ADR 0027): after each write, with the upload map, the retry and the stop. The
//! uploads go through an injected uploader that mirrors into a `FakeRemote` with `oh3_upload::run`, or fails as
//! scripted.

use super::tests::{DAY, Thread, at, failure};
use super::*;
use oh3_core::{BreakLength, PeopleWorking, Planning};
use oh3_upload::fake::FakeRemote;
use rstest::rstest;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";
const PASSWORD: &str = "geheim-123";

fn target() -> Target {
    Target {
        host: "sftp.example.de".to_owned(),
        port: 2222,
        user: "oh3".to_owned(),
        folder: "kalender".to_owned(),
    }
}

pub(super) fn config() -> UploadConfig {
    UploadConfig {
        target: target(),
        password: Password::new(PASSWORD.to_owned()),
        trusted: Some(HostKey::parse(KEY).unwrap()),
    }
}

/// One studio and nothing booked: the thread writes its three files and the combined three.
pub(super) fn data() -> PublicCalendarData {
    PublicCalendarData {
        first: DAY,
        last: DAY,
        studios: vec![crate::test_support::studio(1, "Studio 1")],
        types: Vec::new(),
        entries: Vec::new(),
        statuses: HashMap::new(),
        planning: Planning {
            people: PeopleWorking::new(1).unwrap(),
            break_length: BreakLength::new(30).unwrap(),
            ..Planning::default()
        },
    }
}

/// What the uploader was handed in one call.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    target: Target,
    password: String,
    trusted: Option<HostKey>,
    pub(super) deadline: Instant,
}

/// The test side of the uploader: what it saw, the errors it gives next and the remote it mirrors into.
#[derive(Clone, Default)]
pub(super) struct Recorder {
    seen: Arc<Mutex<Vec<Seen>>>,
    errors: Arc<Mutex<VecDeque<UploadError>>>,
    remote: Arc<Mutex<FakeRemote>>,
}

impl Recorder {
    /// The uploader: notes the call, then gives the next scripted error or mirrors into the remote.
    pub(super) fn uploader(&self) -> Uploader {
        let recorder = self.clone();
        Arc::new(move |config, folder, map, deadline| {
            recorder.seen.lock().unwrap().push(Seen {
                target: config.target.clone(),
                password: config.password.expose().to_owned(),
                trusted: config.trusted.clone(),
                deadline,
            });
            if let Some(error) = recorder.errors.lock().unwrap().pop_front() {
                return Err(error);
            }
            let mut remote = recorder.remote.lock().unwrap();
            oh3_upload::run(
                &mut *remote,
                &config.target.folder,
                folder,
                map,
                deadline,
                &Instant::now,
            )
        })
    }

    /// The next upload fails with `error`.
    pub(super) fn fail_next(&self, error: UploadError) {
        self.errors.lock().unwrap().push_back(error);
    }

    pub(super) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub(super) fn calls(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    /// The bytes of `name` in the remote folder `kalender`.
    pub(super) fn remote_file(&self, name: &str) -> Option<Vec<u8>> {
        self.remote
            .lock()
            .unwrap()
            .bytes(&format!("kalender/{name}"))
            .map(<[u8]>::to_vec)
    }
}

/// The number of generated files in the thread's folder.
pub(super) fn files(thread: &Thread) -> usize {
    std::fs::read_dir(thread.folder())
        .unwrap()
        .filter(|entry| oh3_website::is_generated(&entry.as_ref().unwrap().file_name().to_string_lossy()))
        .count()
}

/// A thread on `recorder` with the upload set, its `Due` at start out.
pub(super) fn uploading(recorder: &Recorder) -> Thread {
    let thread = Thread::uploading_with(recorder.uploader());
    assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
    thread.website.set_upload(Some(config()));
    thread
}

/// Answers the `Due` that is out with [`data()`] and takes the `Done` and the event after it.
pub(super) fn written_and(thread: &Thread) -> WebsiteEvent {
    thread.website.answer(Ok(data()));
    let mut events = thread.take(2).into_iter();
    assert!(matches!(events.next(), Some(WebsiteEvent::Done { .. })));
    events.next().unwrap()
}

/// Asks "Jetzt erzeugen" and takes its `Due`.
fn due_now(thread: &Thread) {
    thread.website.generate_now();
    assert_eq!(thread.take(1), vec![WebsiteEvent::Due(DAY)]);
}

fn uploaded(at: ZonedDateTime, uploaded: usize, manual: bool) -> WebsiteEvent {
    WebsiteEvent::Uploaded {
        at,
        uploaded,
        removed: 0,
        manual,
    }
}

pub(super) fn unreachable() -> UploadError {
    UploadError::Unreachable {
        detail: "connection refused".to_owned(),
    }
}

#[test]
fn a_write_with_the_upload_on_goes_up_with_the_target_password_and_key_within_60_seconds() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    let before = Instant::now();

    let event = written_and(&thread);

    let after = Instant::now();
    assert_eq!(event, uploaded(at("08:00"), files(&thread), false));
    let [seen] = recorder.seen().try_into().unwrap();
    assert_eq!(
        (seen.target.clone(), seen.password.as_str(), seen.trusted.clone()),
        (target(), PASSWORD, Some(HostKey::parse(KEY).unwrap()))
    );
    assert!(
        seen.deadline >= before + UPLOAD_TIMEOUT && seen.deadline <= after + UPLOAD_TIMEOUT,
        "the deadline is 60 s after the upload started"
    );
    assert_eq!(
        recorder.remote_file("studios.json"),
        Some(std::fs::read(thread.folder().join("studios.json")).unwrap())
    );
}

#[test]
fn an_upload_set_to_none_ends_the_uploads() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    assert!(matches!(written_and(&thread), WebsiteEvent::Uploaded { .. }));

    thread.website.set_upload(None);
    due_now(&thread);
    thread.website.answer(Ok(data()));

    assert!(matches!(thread.take(1).as_slice(), [WebsiteEvent::Done { .. }]));
    thread.clock.settle();
    assert_eq!(recorder.calls(), 1);
}

#[test]
fn a_failed_write_uploads_nothing() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);

    thread.website.answer(Err(failure()));

    assert!(matches!(thread.take(1).as_slice(), [WebsiteEvent::Failed { .. }]));
    thread.clock.settle();
    assert_eq!(recorder.calls(), 0);
}

#[test]
fn setting_the_upload_uploads_nothing_by_itself() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    thread.website.answer(Ok(data()));
    thread.take(2);

    thread.website.set_upload(Some(config()));
    thread.clock.settle();

    assert_eq!(recorder.calls(), 1);
}

#[test]
fn a_run_without_changes_uploads_nothing_and_after_set_upload_all_files_go_up_again() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    assert_eq!(written_and(&thread), uploaded(at("08:00"), files(&thread), false));

    due_now(&thread);
    assert_eq!(written_and(&thread), uploaded(at("08:00"), 0, true), "nothing changed");

    thread.website.set_upload(Some(config()));
    due_now(&thread);
    assert_eq!(
        written_and(&thread),
        uploaded(at("08:00"), files(&thread), true),
        "the map was emptied"
    );
}

#[test]
fn a_retrying_failure_is_tried_again_alone_5_minutes_later() {
    let recorder = Recorder::default();
    recorder.fail_next(unreachable());
    let thread = uploading(&recorder);
    assert_eq!(
        written_and(&thread),
        WebsiteEvent::UploadFailed {
            at: at("08:00"),
            error: unreachable(),
            manual: false
        }
    );

    thread.clock.set(at("08:04"));
    thread.clock.settle();
    assert_eq!(recorder.calls(), 1, "not before 5 minutes");
    thread.clock.set(at("08:05"));

    assert_eq!(
        thread.take(1),
        vec![uploaded(at("08:05"), files(&thread), false)],
        "the upload alone, no Due"
    );
    assert_eq!(recorder.calls(), 2);
}

#[rstest]
#[case::login_refused(UploadError::LoginRefused)]
#[case::key_unknown(UploadError::KeyUnknown(Box::new(HostKey::parse(KEY).unwrap())))]
fn a_failure_without_retries_stops_the_uploads_until_the_next_set_upload(#[case] error: UploadError) {
    let recorder = Recorder::default();
    recorder.fail_next(error);
    let thread = uploading(&recorder);
    assert!(matches!(
        written_and(&thread),
        WebsiteEvent::UploadFailed { manual: false, .. }
    ));

    thread.clock.set(at("08:10"));
    thread.clock.settle();
    due_now(&thread);
    thread.website.answer(Ok(data()));
    assert!(matches!(thread.take(1).as_slice(), [WebsiteEvent::Done { .. }]));
    thread.clock.settle();
    assert_eq!(recorder.calls(), 1, "no retry and no upload after the next write");

    thread.website.set_upload(Some(config()));
    due_now(&thread);
    assert_eq!(written_and(&thread), uploaded(at("08:10"), files(&thread), true));
}

#[test]
fn a_run_while_a_retry_is_pending_uploads_and_ends_the_retry() {
    let recorder = Recorder::default();
    recorder.fail_next(unreachable());
    let thread = uploading(&recorder);
    written_and(&thread);
    thread.clock.set(at("08:01"));

    due_now(&thread);

    assert_eq!(written_and(&thread), uploaded(at("08:01"), files(&thread), true));
    thread.clock.set(at("08:06"));
    thread.clock.settle();
    assert_eq!(recorder.calls(), 2, "no retry after the upload that worked");
}

#[test]
fn set_upload_ends_a_pending_retry() {
    let recorder = Recorder::default();
    recorder.fail_next(unreachable());
    let thread = uploading(&recorder);
    written_and(&thread);

    thread.website.set_upload(Some(config()));
    thread.clock.set(at("08:06"));
    thread.clock.settle();

    assert_eq!(recorder.calls(), 1);
}

#[test]
fn a_failed_upload_of_jetzt_erzeugen_is_manual() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    thread.website.answer(Err(failure()));
    thread.take(1);
    recorder.fail_next(UploadError::Timeout);

    due_now(&thread);

    assert_eq!(
        written_and(&thread),
        WebsiteEvent::UploadFailed {
            at: at("08:00"),
            error: UploadError::Timeout,
            manual: true
        }
    );
}

#[test]
fn the_config_shows_no_password_in_debug() {
    let shown = format!("{:?} {:?}", config(), WebsiteCommand::SetUpload(Some(config())));

    assert!(!shown.contains(PASSWORD), "{shown}");
    assert!(shown.contains("sftp.example.de"), "{shown}");
}
