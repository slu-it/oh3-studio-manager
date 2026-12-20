//! The website thread at the app's exit (ADR 0027, "At exit"): what is left is made and uploaded within the budget,
//! nothing left ends the thread at once, and a thread that overruns the budget is left behind.

use super::tests::{DAY, Thread};
use super::upload_tests::{Recorder, config, data, files, unreachable, uploading, written_and};
use super::*;
use std::sync::Mutex;

/// The upload path of `name` in the thread's folder.
fn local(thread: &Thread, name: &str) -> Option<Vec<u8>> {
    std::fs::read(thread.folder().join(name)).ok()
}

/// The file name of studio 2's JSON.
fn studio_2_json() -> String {
    format!("{}.json", oh3_website::file_stem(crate::test_support::id(2)))
}

/// [`data()`] with a second studio: writing it changes the files.
fn more_data() -> PublicCalendarData {
    let mut data = data();
    data.studios.push(crate::test_support::studio(2, "Studio 2"));
    data
}

/// The reads `finish` asked for: the date and the deadline, each answered with `answer`.
struct Reads {
    seen: Mutex<Vec<(Date, Instant)>>,
}

impl Reads {
    fn new() -> Self {
        Self {
            seen: Mutex::new(Vec::new()),
        }
    }

    fn read(
        &self,
        answer: Option<Result<PublicCalendarData, Failure>>,
    ) -> impl FnOnce(Date, Instant) -> Option<Result<PublicCalendarData, Failure>> + '_ {
        move |today, deadline| {
            self.seen.lock().unwrap().push((today, deadline));
            answer
        }
    }

    fn seen(&self) -> Vec<(Date, Instant)> {
        self.seen.lock().unwrap().clone()
    }
}

/// Takes the handle out of `thread`, keeping its folder.
fn finish(
    thread: Thread,
    budget: Duration,
    read: impl FnOnce(Date, Instant) -> Option<Result<PublicCalendarData, Failure>>,
) -> (WebsiteExit, tempfile::TempDir) {
    let Thread { website, tmp, .. } = thread;
    (website.finish(budget, read), tmp)
}

#[test]
fn with_nothing_left_the_thread_ends_at_once_without_a_read_or_an_upload() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    assert!(matches!(written_and(&thread), WebsiteEvent::Uploaded { .. }));
    let reads = Reads::new();
    let started = Instant::now();

    let (exit, _tmp) = finish(thread, EXIT_BUDGET, reads.read(None));

    assert_eq!(exit, WebsiteExit::Ended);
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    assert_eq!(reads.seen(), vec![]);
    assert_eq!(recorder.calls(), 1, "only the upload before the exit");
}

#[test]
fn a_change_left_is_read_once_written_and_uploaded_by_the_budgets_end_then_the_thread_ends() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    written_and(&thread);
    thread.website.changed();
    thread.clock.settle();
    let reads = Reads::new();
    let started = Instant::now();

    let folder = thread.folder();
    let (exit, _tmp) = finish(thread, EXIT_BUDGET, reads.read(Some(Ok(more_data()))));

    assert_eq!(exit, WebsiteExit::Ended);
    let [(today, deadline)] = reads.seen().try_into().unwrap();
    assert_eq!(today, DAY);
    assert!(deadline >= started + EXIT_BUDGET && deadline <= Instant::now() + EXIT_BUDGET);
    let seen = recorder.seen();
    assert_eq!(seen.len(), 2, "one upload at exit");
    assert_eq!(seen[1].deadline, deadline, "the upload ends with the budget");
    let written = std::fs::read(folder.join(studio_2_json())).unwrap();
    assert_eq!(recorder.remote_file(&studio_2_json()), Some(written));
}

#[test]
fn a_change_left_is_written_also_without_an_upload() {
    let recorder = Recorder::default();
    let thread = Thread::uploading_with(recorder.uploader());
    assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
    thread.website.answer(Ok(data()));
    thread.take(1);
    thread.website.changed();
    thread.clock.settle();
    assert_eq!(local(&thread, &studio_2_json()), None);

    let folder = thread.folder();
    let (exit, _tmp) = finish(thread, EXIT_BUDGET, |_, _| Some(Ok(more_data())));

    assert_eq!(exit, WebsiteExit::Ended);
    assert!(folder.join(studio_2_json()).exists());
    assert_eq!(recorder.calls(), 0);
}

#[test]
fn a_failed_upload_left_is_uploaded_again_without_a_read() {
    let recorder = Recorder::default();
    recorder.fail_next(unreachable());
    let thread = uploading(&recorder);
    assert!(matches!(written_and(&thread), WebsiteEvent::UploadFailed { .. }));
    let reads = Reads::new();
    let started = Instant::now();

    let (exit, _tmp) = finish(thread, EXIT_BUDGET, reads.read(None));

    assert_eq!(exit, WebsiteExit::Ended);
    assert_eq!(reads.seen(), vec![]);
    let seen = recorder.seen();
    assert_eq!(seen.len(), 2, "the upload again at exit");
    assert!(seen[1].deadline >= started + EXIT_BUDGET && seen[1].deadline <= Instant::now() + EXIT_BUDGET);
}

#[test]
fn a_change_left_without_data_uploads_only_a_failed_upload_again() {
    let recorder = Recorder::default();
    recorder.fail_next(unreachable());
    let thread = uploading(&recorder);
    written_and(&thread);
    let files_before = files(&thread);
    thread.website.changed();
    thread.clock.settle();

    let (exit, tmp) = finish(thread, EXIT_BUDGET, |_, _| None);

    assert_eq!(exit, WebsiteExit::Ended);
    assert_eq!(recorder.calls(), 2, "the upload again, of the files as they were");
    assert_eq!(
        std::fs::read_dir(tmp.path().join("website")).unwrap().count(),
        files_before
    );
}

#[test]
fn a_change_left_without_data_and_no_failed_upload_uploads_nothing() {
    let recorder = Recorder::default();
    let thread = uploading(&recorder);
    assert!(matches!(written_and(&thread), WebsiteEvent::Uploaded { .. }));
    thread.website.changed();
    thread.clock.settle();

    let (exit, _tmp) = finish(thread, EXIT_BUDGET, |_, _| None);

    assert_eq!(exit, WebsiteExit::Ended);
    assert_eq!(recorder.calls(), 1, "only the upload before the exit");
}

#[test]
fn a_thread_that_overruns_the_budget_is_left_behind() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let uploader: Uploader = Arc::new(move |_, _, _, _| {
        // Blocks until the test lets it go, as a dead host would until the transport's timeouts.
        let _ = gate.lock().unwrap().recv();
        Err(UploadError::Timeout)
    });
    let thread = Thread::uploading_with(uploader);
    // Declared after the thread, so dropped before it if the test fails: the thread's join must not wait for the gate.
    let release = release;
    assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
    thread.website.set_upload(Some(config()));
    thread.website.changed();
    thread.clock.settle();
    let budget = Duration::from_millis(300);
    let Thread { website, tmp: _tmp, .. } = thread;
    let (exited, exit) = mpsc::channel();

    // On a thread of its own, so that a `finish` that overruns fails the test instead of hanging it.
    std::thread::spawn(move || {
        let _ = exited.send(website.finish(budget, |_, _| Some(Ok(data()))));
    });

    assert_eq!(
        exit.recv_timeout(budget + Duration::from_secs(2)),
        Ok(WebsiteExit::Detached)
    );
    drop(release);
}

#[test]
fn a_fake_answers_the_exit_it_was_given_and_sees_the_answer_read_for_it() {
    let (website, thread) = Website::fake();
    thread.answer_exit_with(ExitWork::Data(DAY));
    let reads = Reads::new();

    let exit = website.finish(EXIT_BUDGET, reads.read(Some(Ok(data()))));

    assert_eq!(exit, WebsiteExit::Ended);
    assert_eq!(reads.seen().len(), 1);
    assert!(matches!(
        thread.commands().as_slice(),
        [WebsiteCommand::Exit { .. }, WebsiteCommand::Answer(Ok(_))]
    ));
}

#[test]
fn a_fake_without_an_exit_answer_has_nothing_left() {
    let (website, thread) = Website::fake();
    let reads = Reads::new();

    let exit = website.finish(EXIT_BUDGET, reads.read(None));

    assert_eq!(exit, WebsiteExit::Ended);
    assert_eq!(reads.seen(), vec![]);
    assert!(matches!(thread.commands().as_slice(), [WebsiteCommand::Exit { .. }]));
}
