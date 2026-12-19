//! The reveal command, the runner with its timeout and the reveal thread.

use std::sync::Mutex;

use rstest::rstest;

use super::*;

#[rstest]
#[case::macos(true, "open")]
#[case::elsewhere(false, "xdg-open")]
fn the_command_is_the_systems_opener_with_the_folder_as_one_argument(#[case] macos: bool, #[case] program: &str) {
    let (got, args) = reveal_command_for(macos, Path::new("/Users/a b/Backups"));

    assert_eq!(got, program);
    assert_eq!(args, [OsString::from("/Users/a b/Backups")]);
}

#[test]
fn the_command_of_this_system_is_the_one_for_its_kind() {
    let (program, _) = reveal_command(Path::new("/x"));

    assert_eq!(program, if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
}

#[test]
fn a_command_that_cannot_start_is_a_spawn_failure() {
    let outcome = run_command("/nonexistent/oh3-no-such-program", &[], Duration::from_secs(5));

    assert!(matches!(outcome, Outcome::SpawnFailed(_)), "{outcome:?}");
}

#[cfg(unix)]
#[test]
fn a_command_that_exits_is_told_by_its_status() {
    let ok = run_command("true", &[], Duration::from_secs(5));
    let failed = run_command("false", &[], Duration::from_secs(5));

    assert!(matches!(ok, Outcome::Exited { success: true }), "{ok:?}");
    assert!(matches!(failed, Outcome::Exited { success: false }), "{failed:?}");
}

#[cfg(unix)]
#[test]
fn a_command_still_running_after_the_timeout_is_killed() {
    let started = Instant::now();

    let outcome = run_command("sleep", &[OsString::from("5")], Duration::from_millis(50));

    assert!(matches!(outcome, Outcome::TimedOut), "{outcome:?}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "waited for the child: {:?}",
        started.elapsed()
    );
}

/// A runner that records the folders it is given.
fn recording() -> (Runner, Arc<Mutex<Vec<PathBuf>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let runner: Runner = Arc::new(move |folder| record.lock().unwrap().push(folder.to_owned()));
    (runner, seen)
}

fn result_of(receiver: Option<Receiver<Revealed>>) -> Revealed {
    receiver
        .expect("thread started")
        .recv_timeout(Duration::from_secs(5))
        .expect("the thread answered")
}

#[test]
fn a_missing_default_folder_is_made_and_then_shown() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("backups");
    let (runner, seen) = recording();

    let result = result_of(reveal(folder.clone(), true, runner, &egui::Context::default()));

    assert_eq!(result, Revealed::Shown);
    assert!(folder.is_dir(), "made");
    assert_eq!(*seen.lock().unwrap(), [folder]);
}

#[test]
fn a_missing_picked_folder_is_not_made_and_not_shown() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("gone");
    let (runner, seen) = recording();

    let result = result_of(reveal(folder.clone(), false, runner, &egui::Context::default()));

    assert_eq!(result, Revealed::NotFound(folder.clone()));
    assert!(!folder.exists(), "made");
    assert!(seen.lock().unwrap().is_empty(), "runner called");
}

#[test]
fn a_picked_folder_that_is_there_is_shown_on_the_reveal_thread() {
    let data = tempfile::tempdir().unwrap();
    let thread = Arc::new(Mutex::new(None));
    let record = Arc::clone(&thread);
    let runner: Runner = Arc::new(move |_| *record.lock().unwrap() = std::thread::current().name().map(str::to_owned));

    let result = result_of(reveal(data.path().to_owned(), false, runner, &egui::Context::default()));

    assert_eq!(result, Revealed::Shown);
    assert_eq!(thread.lock().unwrap().as_deref(), Some("oh3-reveal"));
}
