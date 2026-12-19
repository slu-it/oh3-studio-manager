//! The check of a picked folder, the start folder and the picker thread.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::*;

/// A data folder with its default and staging folders made.
fn data_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(BACKUP_DIR_NAME)).unwrap();
    std::fs::create_dir(dir.path().join(STAGING_DIR_NAME)).unwrap();
    dir
}

#[test]
fn the_default_folder_is_no_folder_also_through_a_dotdot_path() {
    let data = data_dir();
    let default = data.path().join(BACKUP_DIR_NAME);
    let roundabout = data.path().join(STAGING_DIR_NAME).join("..").join(BACKUP_DIR_NAME);

    assert_eq!(check_pick(&default, data.path()), Ok(None));
    assert_eq!(check_pick(&roundabout, data.path()), Ok(None));
}

#[test]
fn another_folder_is_taken_as_picked() {
    let data = data_dir();
    let other = tempfile::tempdir().unwrap();

    assert_eq!(check_pick(other.path(), data.path()), Ok(Some(other.path().to_owned())));
}

#[test]
fn the_staging_folder_and_a_folder_in_it_are_refused() {
    let data = data_dir();
    let staging = data.path().join(STAGING_DIR_NAME);
    let inside = staging.join("restore");
    std::fs::create_dir(&inside).unwrap();

    assert_eq!(check_pick(&staging, data.path()), Err(Refusal::Staging));
    assert_eq!(check_pick(&inside, data.path()), Err(Refusal::Staging));
    // Not yet made: still the staging folder's inside.
    assert_eq!(check_pick(&staging.join("later"), data.path()), Err(Refusal::Staging));
}

#[test]
fn a_folder_that_only_starts_like_staging_is_taken() {
    let data = data_dir();
    let near = data.path().join(format!("{STAGING_DIR_NAME}-2"));
    std::fs::create_dir(&near).unwrap();

    assert_eq!(check_pick(&near, data.path()), Ok(Some(near.clone())));
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_refused() {
    use std::os::unix::ffi::OsStrExt;
    let data = data_dir();
    let odd = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/caf\xe9"));

    assert_eq!(check_pick(odd, data.path()), Err(Refusal::NotUtf8));
}

#[test]
fn the_dialog_opens_in_the_current_folder_when_it_is_there() {
    let data = tempfile::tempdir().unwrap();
    let current = tempfile::tempdir().unwrap();
    let default = data.path().join(BACKUP_DIR_NAME);

    assert_eq!(start_folder(Some(current.path()), &default), current.path());
    assert!(!default.exists(), "the default folder was made without need");
}

#[test]
fn the_dialog_opens_in_the_default_folder_made_when_the_current_one_is_gone_or_unset() {
    let data = tempfile::tempdir().unwrap();
    let default = data.path().join(BACKUP_DIR_NAME);
    let gone = data.path().join("gone");

    assert_eq!(start_folder(Some(&gone), &default), default);
    assert!(default.is_dir(), "made");
    assert!(!gone.exists(), "a picked folder is never made");
    std::fs::remove_dir(&default).unwrap();
    assert_eq!(start_folder(None, &default), default);
    assert!(default.is_dir(), "made again");
}

/// Polls `state` until it has an answer.
fn answer(state: &mut PickerState) -> Picked {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if !state.is_pending() || Instant::now() > deadline {
            return None;
        }
        if let Some(done) = state.poll() {
            return Some(done);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_pick_runs_on_the_picker_thread_from_the_start_folder_and_comes_back_checked() {
    let data = data_dir();
    let other = tempfile::tempdir().unwrap();
    let seen = Arc::new(Mutex::new(None));
    let picked = other.path().to_owned();
    let record = Arc::clone(&seen);
    let mut state = PickerState::new(Arc::new(move |request| {
        *record.lock().unwrap() = Some((request, std::thread::current().name().map(str::to_owned)));
        Some(picked.clone())
    }));

    state.start_folder_pick(&egui::Context::default(), None, data.path().to_owned());
    assert!(state.is_pending());
    let done = answer(&mut state);

    assert_eq!(done, Some(Ok(Some(other.path().to_owned()))));
    assert!(!state.is_pending(), "answered");
    let (request, thread) = seen.lock().unwrap().take().unwrap();
    assert_eq!(
        request,
        PickRequest::Folder {
            start: data.path().join(BACKUP_DIR_NAME)
        }
    );
    assert_eq!(thread.as_deref(), Some("oh3-picker"));
}

#[test]
fn a_second_pick_while_one_is_open_is_not_started() {
    let data = data_dir();
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let starts = Arc::new(Mutex::new(0));
    let counted = Arc::clone(&starts);
    let mut state = PickerState::new(Arc::new(move |_| {
        *counted.lock().unwrap() += 1;
        let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
        None
    }));

    state.start_folder_pick(&egui::Context::default(), None, data.path().to_owned());
    state.start_folder_pick(&egui::Context::default(), None, data.path().to_owned());
    release.send(()).unwrap();
    let _ = answer(&mut state);

    assert_eq!(*starts.lock().unwrap(), 1);
}

#[test]
fn the_debug_text_tells_whether_a_pick_is_open() {
    let data = data_dir();
    let mut state = PickerState::new(Arc::new(|_| None));
    assert!(format!("{state:?}").contains("pending: false"), "{state:?}");
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    state.picker = Arc::new(move |_| {
        wait.lock().unwrap().recv_timeout(Duration::from_secs(5)).ok();
        None
    });

    state.start_folder_pick(&egui::Context::default(), None, data.path().to_owned());

    assert!(format!("{state:?}").contains("pending: true"), "{state:?}");
    release.send(()).unwrap();
}

#[cfg(unix)]
#[test]
fn a_folder_not_made_yet_in_staging_is_refused_also_through_a_symlinked_path() {
    let data = data_dir();
    let elsewhere = tempfile::tempdir().unwrap();
    let link = elsewhere.path().join("data");
    std::os::unix::fs::symlink(data.path(), &link).unwrap();

    let result = check_pick(&link.join(STAGING_DIR_NAME).join("later"), data.path());

    assert_eq!(result, Err(Refusal::Staging));
}
