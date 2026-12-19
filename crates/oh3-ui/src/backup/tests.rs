use super::*;
use crate::test_support::name;
use oh3_core::{BackupInterval, StudioColor};
use oh3_storage::{DATABASE_FILE_NAME, Database, StorageError};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use tempfile::TempDir;

/// How long a test waits for the thread before it counts as failed.
pub(super) const DEADLINE: Duration = Duration::from_secs(10);

/// The tick of the tests: the thread looks at the clock every 10 ms.
pub(super) const TEST_TICK: Duration = Duration::from_millis(10);

/// `hh:mm` on 2026-12-19 in Berlin (winter time, +01:00).
fn at(time: &str) -> ZonedDateTime {
    format!("2026-12-19T{time}:00+01:00")
        .parse::<Timestamp>()
        .unwrap()
        .to_zoned_datetime(oh3_core::berlin().clone())
}

/// The file name of a backup of `kind` (`interval`, `manual`, `exit`) taken at `hh:mm` on 2026-12-19.
pub(super) fn file(time: &str, kind: &str) -> String {
    format!(
        "oh3-backup_2026-12-19_{}-00+0100_{kind}.sqlite3",
        time.replace(':', "-")
    )
}

/// The names of the files in `folder`; none when it is missing.
pub(super) fn files(folder: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder).map_or_else(
        |_| BTreeSet::new(),
        |entries| {
            entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        },
    )
}

/// The names given, as [`files`] returns them.
pub(super) fn set(names: &[String]) -> BTreeSet<String> {
    names.iter().cloned().collect()
}

/// Equality for the tests that compare whole event lists; production has none, because a `Store` has none. A
/// `Restored` equals nothing here: the restore tests match its outcome instead.
impl PartialEq for BackupEvent {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Latest(a), Self::Latest(b)) => a == b,
            (Self::Running(a), Self::Running(b)) => a == b,
            (
                Self::Done { name, path },
                Self::Done {
                    name: other_name,
                    path: other_path,
                },
            ) => (name, path) == (other_name, other_path),
            (Self::Skipped, Self::Skipped) => true,
            (
                Self::Failed { kind, detail },
                Self::Failed {
                    kind: other_kind,
                    detail: other_detail,
                },
            ) => (kind, detail) == (other_kind, other_detail),
            _ => false,
        }
    }
}

/// The `Done` event of the backup `file_name` in `folder`.
fn done(folder: &Path, file_name: &str) -> BackupEvent {
    BackupEvent::Done {
        name: BackupName::parse(file_name).unwrap(),
        path: folder.join(file_name),
    }
}

/// The clock a test moves on; the thread reports every read.
pub(super) struct TestClock {
    now: Arc<Mutex<ZonedDateTime>>,
    reads: mpsc::Receiver<ZonedDateTime>,
}

impl TestClock {
    /// The clock at `hh:mm` and the thread's side of it.
    pub(super) fn at(time: &str) -> (TestClock, Clock) {
        let now = Arc::new(Mutex::new(at(time)));
        let (read, reads) = mpsc::channel();
        let shared = Arc::clone(&now);
        let clock: Clock = Arc::new(move || {
            let now = shared.lock().unwrap().clone();
            // The test may be gone while a detached thread still runs.
            let _ = read.send(now.clone());
            now
        });
        (TestClock { now, reads }, clock)
    }

    pub(super) fn set(&self, time: &str) {
        *self.now.lock().unwrap() = at(time);
    }

    /// Waits until the thread has read the current time twice from now on. With no command on its way, it has then
    /// done everything it had to do at this time: each turn of its loop reads the clock once, and the second read comes
    /// after the turn of the first one has ended.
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

/// A backup thread on a test clock, the data folder and the notify signals.
pub(super) struct Thread {
    pub(super) backups: Backups,
    pub(super) signals: mpsc::Receiver<()>,
    pub(super) clock: TestClock,
    /// Notify calls already taken while waiting for an answer.
    notified: usize,
}

impl Thread {
    /// Starts the thread for `data_dir` at 08:00 with `settings` and the given write.
    pub(super) fn start_with_write(data_dir: &Path, settings: BackupSettings, write: Write) -> Thread {
        let (clock, thread_clock) = TestClock::at("08:00");
        let (signal, signals) = mpsc::channel();
        let setup = worker::Setup {
            data_dir: data_dir.to_path_buf(),
            settings,
            clock: thread_clock,
            tick: TEST_TICK,
            write,
        };
        let backups = Backups::launch(
            setup,
            move || {
                let _ = signal.send(());
            },
            spawn_thread,
        );
        Thread {
            backups,
            signals,
            clock,
            notified: 0,
        }
    }

    /// Starts the thread for `data_dir` at 08:00 with `settings` and the real write.
    pub(super) fn start(data_dir: &Path, settings: BackupSettings) -> Thread {
        Self::start_with_write(data_dir, settings, Box::new(BackupSource::write))
    }

    /// Everything the thread sent up to now, with no command on its way; checks one notify call per event.
    pub(super) fn until_now(&mut self) -> Vec<BackupEvent> {
        self.clock.settle();
        let events = self.backups.try_events();
        let notified = std::mem::take(&mut self.notified) + self.signals.try_iter().count();
        assert_eq!(notified, events.len(), "notify calls for {events:?}");
        events
    }

    /// Moves the clock to `hh:mm` and returns everything the thread sent up to then.
    fn at(&mut self, time: &str) -> Vec<BackupEvent> {
        self.clock.set(time);
        self.until_now()
    }

    /// Sends `command`, waits for the `answers` events it gives and returns everything the thread sent up to now.
    pub(super) fn answer(&mut self, command: BackupCommand, answers: usize) -> Vec<BackupEvent> {
        self.backups.send(command);
        for _ in 0..answers {
            assert_eq!(self.signals.recv_timeout(DEADLINE), Ok(()), "notify");
            self.notified += 1;
        }
        self.until_now()
    }
}

/// A data folder with the app's database, which stays open as the storage worker's would.
pub(super) fn data_folder() -> (TempDir, Database) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    (tmp, db)
}

/// The default backup folder of `tmp`.
pub(super) fn default_folder(tmp: &TempDir) -> PathBuf {
    tmp.path().join(oh3_storage::BACKUP_DIR_NAME)
}

/// A thread at 08:00 with the default settings, its start events taken.
pub(super) fn started(tmp: &TempDir) -> Thread {
    let mut thread = Thread::start(tmp.path(), BackupSettings::default());
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);
    thread
}

/// A thread whose first interval backup was written at 09:00.
pub(super) fn backed_up_at_nine(tmp: &TempDir) -> Thread {
    let mut thread = started(tmp);
    assert_eq!(
        thread.at("09:00"),
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&default_folder(tmp), &file("09:00", "interval"))
        ]
    );
    thread
}

#[test]
fn start_sends_no_latest_backup_for_an_empty_folder() {
    let (tmp, _db) = data_folder();

    let mut thread = Thread::start(tmp.path(), BackupSettings::default());

    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);
}

#[test]
fn start_sends_the_newest_backup_in_the_folder() {
    let (tmp, _db) = data_folder();
    let folder = default_folder(&tmp);
    std::fs::create_dir(&folder).unwrap();
    for name in [
        file("07:00", "manual"),
        file("07:30", "interval"),
        "notes.txt".to_owned(),
    ] {
        std::fs::write(folder.join(name), "").unwrap();
    }
    let (signal, signals) = mpsc::channel();

    let backups = Backups::start(tmp.path().to_path_buf(), BackupSettings::default(), move || {
        let _ = signal.send(());
    });

    assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "notify");
    assert_eq!(
        backups.try_events(),
        vec![BackupEvent::Latest(BackupName::parse(&file("07:30", "interval")))]
    );
}

#[test]
fn nothing_is_written_before_the_first_due_time() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);

    assert_eq!(thread.at("08:59"), vec![]);

    assert_eq!(files(&default_folder(&tmp)), set(&[]));
}

#[test]
fn the_first_due_backup_of_a_session_is_written_though_nothing_changed() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);

    let events = thread.at("09:00");

    let folder = default_folder(&tmp);
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&folder, &file("09:00", "interval"))
        ]
    );
    assert_eq!(files(&folder), set(&[file("09:00", "interval")]));
}

#[test]
fn a_due_backup_without_changes_is_skipped() {
    let (tmp, _db) = data_folder();
    let mut thread = backed_up_at_nine(&tmp);

    assert_eq!(thread.at("10:00"), vec![BackupEvent::Skipped]);

    assert_eq!(files(&default_folder(&tmp)), set(&[file("09:00", "interval")]));
}

#[test]
fn a_change_through_the_app_makes_the_next_due_backup_write() {
    let (tmp, db) = data_folder();
    let mut thread = backed_up_at_nine(&tmp);

    db.add_studio(&name("A"), StudioColor::Blue).unwrap();
    let events = thread.at("10:00");

    let folder = default_folder(&tmp);
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&folder, &file("10:00", "interval"))
        ]
    );
    assert_eq!(
        files(&folder),
        set(&[file("09:00", "interval"), file("10:00", "interval")])
    );
}

#[test]
fn now_writes_a_manual_backup_each_time_even_when_unchanged() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    let folder = default_folder(&tmp);

    thread.clock.set("08:10");
    let first = thread.answer(BackupCommand::Now, 2);
    thread.clock.set("08:20");
    let second = thread.answer(BackupCommand::Now, 2);

    assert_eq!(
        [first, second],
        [
            vec![
                BackupEvent::Running(BackupKind::Manual),
                done(&folder, &file("08:10", "manual"))
            ],
            vec![
                BackupEvent::Running(BackupKind::Manual),
                done(&folder, &file("08:20", "manual"))
            ],
        ]
    );
    assert_eq!(files(&folder), set(&[file("08:10", "manual"), file("08:20", "manual")]));
}

#[test]
fn after_a_manual_backup_an_unchanged_due_backup_is_skipped() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    thread.clock.set("08:30");
    assert_eq!(thread.answer(BackupCommand::Now, 2).len(), 2);

    assert_eq!(thread.at("09:00"), vec![BackupEvent::Skipped]);

    assert_eq!(files(&default_folder(&tmp)), set(&[file("08:30", "manual")]));
}

#[test]
fn another_folder_is_answered_with_its_newest_backup_and_keeps_the_due_time() {
    let (tmp, db) = data_folder();
    let picked = tempfile::tempdir().unwrap();
    std::fs::write(picked.path().join(file("06:00", "exit")), "").unwrap();
    let mut thread = started(&tmp);
    // A manual backup off the grid: a timer counted again from it would be due at 09:40.
    thread.clock.set("08:40");
    assert_eq!(thread.answer(BackupCommand::Now, 2).len(), 2);
    thread.clock.set("08:50");

    let latest = thread.answer(
        BackupCommand::SetSettings(BackupSettings {
            folder: Some(picked.path().to_path_buf()),
            ..BackupSettings::default()
        }),
        1,
    );
    db.add_studio(&name("A"), StudioColor::Blue).unwrap();
    let due = thread.at("09:00");

    assert_eq!(
        latest,
        vec![BackupEvent::Latest(BackupName::parse(&file("06:00", "exit")))]
    );
    assert_eq!(
        due,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(picked.path(), &file("09:00", "interval"))
        ]
    );
    assert_eq!(
        files(picked.path()),
        set(&[file("06:00", "exit"), file("09:00", "interval")])
    );
    assert_eq!(files(&default_folder(&tmp)), set(&[file("08:40", "manual")]));
}

#[test]
fn a_shorter_interval_that_is_past_runs_at_once_and_keeps_the_folder() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    thread.clock.set("08:20");

    let events = thread.answer(
        BackupCommand::SetSettings(BackupSettings {
            interval: BackupInterval::Minutes15,
            ..BackupSettings::default()
        }),
        2,
    );

    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&default_folder(&tmp), &file("08:20", "interval"))
        ]
    );
}

#[test]
fn an_interval_turned_off_writes_nothing_while_hours_pass() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    let off = BackupSettings {
        interval: BackupInterval::Off,
        ..BackupSettings::default()
    };

    assert_eq!(thread.answer(BackupCommand::SetSettings(off), 0), vec![]);
    assert_eq!(thread.at("09:00"), vec![]);
    assert_eq!(thread.at("13:00"), vec![]);

    assert_eq!(files(&default_folder(&tmp)), set(&[]));
}

#[test]
fn a_missing_picked_folder_fails_and_the_timer_keeps_running() {
    let (tmp, _db) = data_folder();
    let missing = tmp.path().join("iCloud Drive");
    let mut thread = Thread::start(
        tmp.path(),
        BackupSettings {
            folder: Some(missing.clone()),
            ..BackupSettings::default()
        },
    );
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);

    let failed = thread.at("09:00");
    std::fs::create_dir(&missing).unwrap();
    let written = thread.at("10:00");

    let detail = StorageError::BackupFolderMissing { path: missing.clone() }.to_string();
    assert!(detail.contains("iCloud Drive"), "{detail}");
    assert_eq!(
        failed,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            BackupEvent::Failed {
                kind: Some(BackupKind::Interval),
                detail
            }
        ]
    );
    assert_eq!(
        written,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&missing, &file("10:00", "interval"))
        ]
    );
    assert_eq!(files(&missing), set(&[file("10:00", "interval")]));
}

#[test]
fn a_database_that_cannot_be_opened_fails_at_start_and_the_next_command_opens_it() {
    let tmp = tempfile::tempdir().unwrap();
    let mut thread = Thread::start(tmp.path(), BackupSettings::default());

    let at_start = thread.until_now();
    let _db = Database::open_in(tmp.path()).unwrap();
    thread.clock.set("08:10");
    let now = thread.answer(BackupCommand::Now, 2);

    let [BackupEvent::Failed { kind: None, detail }, BackupEvent::Latest(None)] = at_start.as_slice() else {
        panic!("{at_start:?}");
    };
    assert!(detail.contains(DATABASE_FILE_NAME), "{detail}");
    assert_eq!(
        now,
        vec![
            BackupEvent::Running(BackupKind::Manual),
            done(&default_folder(&tmp), &file("08:10", "manual"))
        ]
    );
    assert!(!thread.backups.gone());
}

#[test]
fn a_running_thread_is_not_gone() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);

    thread.answer(BackupCommand::Now, 2);

    assert!(!thread.backups.gone());
}
