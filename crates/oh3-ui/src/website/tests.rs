use super::*;
use crate::store::FailureKind;
use jiff::Timestamp;
use jiff::civil::date;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long a test waits for the thread before it counts as failed.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);

/// The tick of the tests: the thread looks at the clock every 10 ms.
const TEST_TICK: Duration = Duration::from_millis(10);

pub(super) const DAY: Date = date(2026, 12, 19);

/// An instant with its offset ("2026-12-20T00:00:00+01:00"), in Berlin.
pub(super) fn instant(text: &str) -> ZonedDateTime {
    text.parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(oh3_core::berlin().clone())
}

/// `hh:mm` on [`DAY`] in Berlin (winter time, +01:00).
pub(super) fn at(time: &str) -> ZonedDateTime {
    instant(&format!("2026-12-19T{time}:00+01:00"))
}

pub(super) fn failure() -> Failure {
    Failure::new(FailureKind::Load, "database is locked")
}

/// The clock a test moves on; the thread reports every read.
pub(super) struct TestClock {
    now: Arc<Mutex<ZonedDateTime>>,
    reads: mpsc::Receiver<ZonedDateTime>,
}

impl TestClock {
    /// The clock at 08:00 on [`DAY`] and the thread's side of it.
    pub(super) fn new() -> (TestClock, Clock) {
        let now = Arc::new(Mutex::new(at("08:00")));
        let (read, reads) = mpsc::channel();
        let shared = Arc::clone(&now);
        let clock: Clock = Arc::new(move || {
            let now = shared.lock().unwrap().clone();
            // The test may be gone while the thread still runs.
            let _ = read.send(now.clone());
            now
        });
        (TestClock { now, reads }, clock)
    }

    pub(super) fn set(&self, now: ZonedDateTime) {
        *self.now.lock().unwrap() = now;
    }

    /// Waits until the thread has read the current time twice from now on: the command sent before was taken by then
    /// (its turn of the loop has ended or reads the clock itself).
    pub(super) fn settle(&self) {
        self.reads.try_iter().for_each(drop);
        let current = self.now.lock().unwrap().clone();
        let mut seen = 0;
        while seen < 2 {
            let read = self.reads.recv_timeout(DEADLINE).expect("the thread reads the clock");
            if read == current {
                seen += 1;
            }
        }
    }
}

/// An uploader for the tests that set no upload: it is never called.
pub(super) fn no_uploads() -> Uploader {
    Arc::new(|_, _, _, _| panic!("no upload is configured"))
}

/// The setup of a test thread writing into `folder`: the test tick, the real quiet, answer timeout and retry.
pub(super) fn setup(folder: PathBuf, clock: Clock, uploader: Uploader) -> worker::Setup {
    worker::Setup {
        folder,
        clock,
        tick: TEST_TICK,
        quiet: QUIET,
        answer_timeout: ANSWER_TIMEOUT,
        uploader,
        retry: RETRY,
    }
}

/// A website thread on a test clock, writing into a temp folder, and the notify signals.
pub(super) struct Thread {
    pub(super) website: Website,
    signals: mpsc::Receiver<()>,
    pub(super) clock: TestClock,
    pub(super) tmp: tempfile::TempDir,
}

impl Thread {
    /// Starts the thread at 08:00 with the test tick and the real quiet and answer timeout, moved on by the clock.
    fn start() -> Thread {
        Thread::uploading_with(no_uploads())
    }

    /// [`Thread::start`] with `uploader`.
    pub(super) fn uploading_with(uploader: Uploader) -> Thread {
        let tmp = tempfile::tempdir().unwrap();
        let (clock, thread_clock) = TestClock::new();
        let (signal, signals) = mpsc::channel();
        let setup = setup(tmp.path().join("website"), thread_clock, uploader);
        let website = Website::launch(
            setup,
            move || {
                let _ = signal.send(());
            },
            spawn_thread,
        );
        Thread {
            website,
            signals,
            clock,
            tmp,
        }
    }

    /// Waits for the next event: one notify call, one event.
    pub(super) fn next(&self) -> Vec<WebsiteEvent> {
        assert_eq!(self.signals.recv_timeout(DEADLINE), Ok(()), "notify");
        self.website.try_events()
    }

    /// Waits for the next `count` events, one notify call each.
    pub(super) fn take(&self, count: usize) -> Vec<WebsiteEvent> {
        let mut events = Vec::new();
        while events.len() < count {
            events.extend(self.next());
        }
        events
    }

    /// The folder the thread writes into.
    pub(super) fn folder(&self) -> PathBuf {
        self.tmp.path().join("website")
    }

    /// A thread whose `Due` at start was answered with a failure.
    fn answered() -> Thread {
        let thread = Thread::start();
        assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
        thread.website.answer(Err(failure()));
        assert_eq!(
            thread.next(),
            vec![WebsiteEvent::Failed {
                detail: failure().detail,
                manual: false
            }]
        );
        thread
    }
}

#[test]
fn the_calendars_are_due_at_start() {
    let thread = Thread::start();

    assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
}

#[test]
fn a_change_is_due_quiet_after_it() {
    let thread = Thread::answered();

    thread.website.changed();
    thread.clock.settle();
    thread.clock.set(at("08:03"));

    assert_eq!(thread.next(), vec![WebsiteEvent::Due(DAY)]);
}

#[test]
fn generate_now_is_due_at_once_and_its_failure_is_manual() {
    let thread = Thread::answered();

    thread.website.generate_now();
    let due = thread.next();
    thread.website.answer(Err(failure()));

    assert_eq!(due, vec![WebsiteEvent::Due(DAY)]);
    assert_eq!(
        thread.next(),
        vec![WebsiteEvent::Failed {
            detail: failure().detail,
            manual: true
        }]
    );
}

#[test]
fn a_new_berlin_date_is_due() {
    let thread = Thread::answered();

    thread.clock.set(instant("2026-12-20T00:00:00+01:00"));

    assert_eq!(thread.next(), vec![WebsiteEvent::Due(date(2026, 12, 20))]);
}

/// Sets its flag when dropped.
struct Ended(Arc<AtomicBool>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn dropping_the_handle_waits_for_the_thread_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let (_clock, thread_clock) = TestClock::new();
    let ended = Arc::new(AtomicBool::new(false));
    let guard = Ended(Arc::clone(&ended));
    let (signal, signals) = mpsc::channel();
    let setup = setup(tmp.path().join("website"), thread_clock, no_uploads());
    // The notify closure, and with it the guard, is dropped when the thread ends.
    let website = Website::launch(
        setup,
        move || {
            let _ = &guard;
            let _ = signal.send(());
        },
        spawn_thread,
    );
    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "the due at start");

    drop(website);

    assert!(ended.load(Ordering::SeqCst));
}

#[test]
fn the_thread_is_named_oh3_website() {
    let tmp = tempfile::tempdir().unwrap();
    let (thread_name, thread_names) = mpsc::channel();

    let _website = Website::start(tmp.path().join("website"), move || {
        let _ = thread_name.send(std::thread::current().name().map(str::to_owned));
    });

    assert_eq!(thread_names.recv_timeout(DEADLINE), Ok(Some("oh3-website".to_owned())));
}

/// A handle whose thread could not be spawned.
fn never_started() -> Website {
    let (_, clock) = TestClock::new();
    let setup = setup(PathBuf::from("website"), clock, no_uploads());
    Website::launch(setup, || {}, |_| Err(io::Error::other("no threads left")))
}

#[test]
fn a_thread_that_cannot_start_is_a_failure_and_gone() {
    let website = never_started();

    assert_eq!(
        website.try_events(),
        vec![WebsiteEvent::Failed {
            detail: "no threads left".to_owned(),
            manual: false
        }]
    );
    assert!(website.gone());
}

#[test]
fn a_command_for_a_thread_that_never_started_makes_it_gone() {
    let website = never_started();

    website.changed();

    assert!(website.gone());
}

#[test]
fn a_running_thread_is_not_gone() {
    let thread = Thread::answered();

    thread.website.changed();
    thread.clock.settle();

    assert!(!thread.website.gone());
}

#[test]
fn fake_events_arrive_via_try_events() {
    let (website, thread) = Website::fake();
    let failed = || WebsiteEvent::Failed {
        detail: "x".to_owned(),
        manual: true,
    };

    thread.emit(WebsiteEvent::Due(DAY));
    thread.emit(failed());

    assert_eq!(website.try_events(), vec![WebsiteEvent::Due(DAY), failed()]);
    assert_eq!(website.try_events(), vec![]);
}

#[test]
fn fake_sees_the_commands_sent() {
    let (website, thread) = Website::fake();

    website.changed();
    website.generate_now();
    website.answer(Err(failure()));

    assert_eq!(
        thread.commands(),
        vec![
            WebsiteCommand::Changed,
            WebsiteCommand::Now,
            WebsiteCommand::Answer(Err(failure()))
        ]
    );
    assert_eq!(thread.commands(), vec![]);
}

#[test]
fn a_fake_is_gone_when_its_thread_is_dropped() {
    let (website, thread) = Website::fake();
    website.try_events();
    assert!(!website.gone());

    drop(thread);

    website.try_events();
    assert!(website.gone());
}
