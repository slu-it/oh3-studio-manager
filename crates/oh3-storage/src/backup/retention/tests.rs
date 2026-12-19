//! Tests of the backup folder housekeeping: finding, pruning, newest and stale temp files.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use jiff::civil::date;
use rstest::rstest;

use super::{backups_in, newest, prune, remove_stale_temps};
use crate::backup::name::{BackupKind, BackupName};

fn name(stamp: &str, kind: &str) -> String {
    format!("oh3-backup_{stamp}_{kind}.sqlite3")
}

/// An interval backup name of 2026-12-<day> at <hour>:00 Berlin winter time.
fn interval(day: u32, hour: u32) -> String {
    name(&format!("2026-12-{day:02}_{hour:02}-00-00+0100"), "interval")
}

fn write(folder: &Path, file_name: &str) {
    fs::write(folder.join(file_name), b"x").unwrap();
}

fn write_all(folder: &Path, names: &[String]) {
    for n in names {
        write(folder, n);
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn parsed(file_name: &str) -> BackupName {
    BackupName::parse(file_name).unwrap()
}

fn deleted_names(pruned: &super::Pruned) -> Vec<String> {
    sorted(
        pruned
            .deleted
            .iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_string())
            .collect(),
    )
}

#[test]
fn twelve_interval_files_including_the_new_one_lose_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let all: Vec<String> = (1..=12).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &all);

    let pruned = prune(tmp.path(), &parsed(&all[11])).unwrap();

    assert_eq!(deleted_names(&pruned), Vec::<String>::new());
    assert!(pruned.failed.is_empty());
    assert_eq!(names_in(tmp.path()), sorted(all));
}

#[test]
fn thirteen_interval_files_lose_the_oldest() {
    let tmp = tempfile::tempdir().unwrap();
    let all: Vec<String> = (1..=13).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &all);

    let pruned = prune(tmp.path(), &parsed(&all[12])).unwrap();

    assert_eq!(deleted_names(&pruned), vec![all[0].clone()]);
    assert_eq!(names_in(tmp.path()), sorted(all[1..].to_vec()));
    assert!(pruned.failed.is_empty());
}

/// Twelve interval files from 04:00 to 15:00 on the 19th exist, the clock was set back and F is written at
/// `written_hour:written_minute`: F stays whatever its place, and the newest others fill the rest.
#[rstest]
#[case::between_the_newest(14, 30, "04-00-00")]
#[case::older_than_all_others(3, 30, "04-00-00")]
fn a_file_written_by_a_clock_set_back_is_kept_and_an_older_one_goes(
    #[case] hour: u32,
    #[case] minute: u32,
    #[case] gone: &str,
) {
    let tmp = tempfile::tempdir().unwrap();
    let existing: Vec<String> = (4..=15).map(|h| interval(19, h)).collect();
    let f = name(&format!("2026-12-19_{hour:02}-{minute:02}-00+0100"), "interval");
    write_all(tmp.path(), &existing);
    write(tmp.path(), &f);

    let pruned = prune(tmp.path(), &parsed(&f)).unwrap();

    let gone = name(&format!("2026-12-19_{gone}+0100"), "interval");
    let mut expected: Vec<String> = existing.clone();
    expected.push(f.clone());
    expected.retain(|n| *n != gone);
    assert_eq!(deleted_names(&pruned), vec![gone]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
    assert!(tmp.path().join(&f).exists());
}

#[test]
fn the_order_follows_the_instant_when_the_clock_goes_back_at_the_end_of_summer_time() {
    // 2026-10-25: 02:30+0200 is 00:30Z, 02:15+0100 is 01:15Z, so the first is the older one.
    let tmp = tempfile::tempdir().unwrap();
    let older = name("2026-10-25_02-30-00+0200", "interval");
    let newer = name("2026-10-25_02-15-00+0100", "interval");
    let later: Vec<String> = (1..=11)
        .map(|d| name(&format!("2026-11-{d:02}_10-00-00+0100"), "interval"))
        .collect();
    write(tmp.path(), &older);
    write(tmp.path(), &newer);
    write_all(tmp.path(), &later);

    let pruned = prune(tmp.path(), &parsed(&later[10])).unwrap();

    let mut expected = later.clone();
    expected.push(newer);
    assert_eq!(deleted_names(&pruned), vec![older]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn manual_files_of_the_same_second_are_all_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let stamp = "2026-12-19_14-00-05+0100";
    let files = [name(stamp, "manual"), format!("oh3-backup_{stamp}_manual-2.sqlite3")];
    write_all(tmp.path(), &files);

    let pruned = prune(tmp.path(), &parsed(&files[1])).unwrap();

    assert_eq!(deleted_names(&pruned), Vec::<String>::new());
    assert_eq!(names_in(tmp.path()), sorted(files.to_vec()));
}

#[test]
fn pre_update_and_pre_restore_are_never_pruned() {
    let tmp = tempfile::tempdir().unwrap();
    for kind in ["pre-update", "pre-restore"] {
        let files: Vec<String> = (1..=15)
            .map(|d| name(&format!("2026-12-{d:02}_10-00-00+0100"), kind))
            .collect();
        write_all(tmp.path(), &files);
        let pruned = prune(tmp.path(), &parsed(&files[14])).unwrap();
        assert_eq!(deleted_names(&pruned), Vec::<String>::new(), "{kind}");
    }
    let mut expected: Vec<String> = Vec::new();
    for kind in ["pre-update", "pre-restore"] {
        expected.extend((1..=15).map(|d| name(&format!("2026-12-{d:02}_10-00-00+0100"), kind)));
    }
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn of_interval_files_of_the_same_second_the_one_without_suffix_is_the_older() {
    let tmp = tempfile::tempdir().unwrap();
    let stamp = "2026-12-01_10-00-00+0100";
    let plain = name(stamp, "interval");
    let second = format!("oh3-backup_{stamp}_interval-2.sqlite3");
    let others: Vec<String> = (2..=12).map(|d| interval(d, 10)).collect();
    write(tmp.path(), &plain);
    write(tmp.path(), &second);
    write_all(tmp.path(), &others);

    let pruned = prune(tmp.path(), &parsed(&others[10])).unwrap();

    let mut expected = others.clone();
    expected.push(second);
    assert_eq!(deleted_names(&pruned), vec![plain]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn the_kinds_are_pruned_independently() {
    let tmp = tempfile::tempdir().unwrap();
    let intervals: Vec<String> = (1..=13).map(|d| interval(d, 10)).collect();
    let exits: Vec<String> = (1..=5)
        .map(|d| name(&format!("2026-11-{d:02}_10-00-00+0100"), "exit"))
        .collect();
    write_all(tmp.path(), &intervals);
    write_all(tmp.path(), &exits);

    let pruned = prune(tmp.path(), &parsed(&intervals[12])).unwrap();

    assert_eq!(deleted_names(&pruned), vec![intervals[0].clone()]);
    let mut expected = intervals[1..].to_vec();
    expected.extend(exits);
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn an_exit_backup_replaces_the_older_exit_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let older = [
        name("2026-12-17_10-00-00+0100", "exit"),
        name("2026-12-18_10-00-00+0100", "exit"),
    ];
    let f = name("2026-12-19_10-00-00+0100", "exit");
    let interval_file = interval(1, 10);
    write_all(tmp.path(), &older);
    write(tmp.path(), &f);
    write(tmp.path(), &interval_file);

    let pruned = prune(tmp.path(), &parsed(&f)).unwrap();

    assert_eq!(deleted_names(&pruned), sorted(older.to_vec()));
    assert_eq!(names_in(tmp.path()), sorted(vec![f, interval_file]));
}

#[test]
fn a_file_written_by_a_clock_set_back_survives_an_exit_prune_as_the_only_one() {
    let tmp = tempfile::tempdir().unwrap();
    let newer = name("2026-12-19_10-00-00+0100", "exit");
    let f = name("2026-12-18_10-00-00+0100", "exit");
    write(tmp.path(), &newer);
    write(tmp.path(), &f);

    let pruned = prune(tmp.path(), &parsed(&f)).unwrap();

    assert_eq!(deleted_names(&pruned), vec![newer]);
    assert_eq!(names_in(tmp.path()), vec![f]);
}

#[test]
fn foreign_names_are_never_touched_even_when_they_would_be_the_oldest() {
    let tmp = tempfile::tempdir().unwrap();
    let foreign = [
        "oh3-backup_2020-01-01_10-00-00+0100_interval Kopie.sqlite3".to_string(),
        "notes.txt".to_string(),
        "oh3-backup_2020-01-01_10-00-00+0100_Interval.sqlite3".to_string(),
        "oh3-backup_2020-01-01_10-00-00+0100_interval.sqlite3.bak".to_string(),
        ".oh3-backup_2020-01-01_10-00-00+0100_interval.sqlite3.tmp.nosync".to_string(),
    ];
    let intervals: Vec<String> = (1..=13).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &foreign);
    write_all(tmp.path(), &intervals);

    let pruned = prune(tmp.path(), &parsed(&intervals[12])).unwrap();

    assert_eq!(deleted_names(&pruned), vec![intervals[0].clone()]);
    let mut expected = foreign.to_vec();
    expected.extend(intervals[1..].to_vec());
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn a_directory_named_like_a_backup_is_neither_counted_nor_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let dir_name = interval(1, 10);
    fs::create_dir(tmp.path().join(&dir_name)).unwrap();
    fs::write(tmp.path().join(&dir_name).join("inside.txt"), b"x").unwrap();
    let files: Vec<String> = (2..=13).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &files);

    let pruned = prune(tmp.path(), &parsed(&files[11])).unwrap();

    // Twelve regular files: nothing to prune, and the directory is not a thirteenth.
    assert_eq!(deleted_names(&pruned), Vec::<String>::new());
    assert!(tmp.path().join(&dir_name).join("inside.txt").exists());
    let mut expected = files.clone();
    expected.push(dir_name);
    assert_eq!(names_in(tmp.path()), sorted(expected));
}

#[test]
fn a_directory_named_like_the_oldest_backup_survives_a_prune_that_deletes_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let dir_name = interval(1, 10);
    fs::create_dir(tmp.path().join(&dir_name)).unwrap();
    let files: Vec<String> = (2..=14).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &files);

    let pruned = prune(tmp.path(), &parsed(&files[12])).unwrap();

    let mut expected = files[1..].to_vec();
    expected.push(dir_name.clone());
    assert_eq!(deleted_names(&pruned), vec![files[0].clone()]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
    assert!(tmp.path().join(&dir_name).is_dir());
}

#[cfg(unix)]
#[test]
fn a_symlink_named_like_a_backup_is_neither_counted_nor_deleted_and_its_target_stays() {
    let tmp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("target.txt");
    fs::write(&target, b"x").unwrap();
    let link_name = interval(1, 10);
    std::os::unix::fs::symlink(&target, tmp.path().join(&link_name)).unwrap();
    let files: Vec<String> = (2..=14).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &files);

    let pruned = prune(tmp.path(), &parsed(&files[12])).unwrap();

    let mut expected = files[1..].to_vec();
    expected.push(link_name.clone());
    assert_eq!(deleted_names(&pruned), vec![files[0].clone()]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
    assert!(tmp.path().join(&link_name).symlink_metadata().is_ok());
    assert!(target.exists());
}

#[test]
fn only_the_given_folder_is_read_and_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let sub = tmp.path().join("older");
    fs::create_dir(&sub).unwrap();
    let in_sub: Vec<String> = (1..=13).map(|d| interval(d, 9)).collect();
    let in_other: Vec<String> = (1..=13).map(|d| interval(d, 8)).collect();
    write_all(&sub, &in_sub);
    write_all(other.path(), &in_other);
    let own: Vec<String> = (1..=3).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &own);

    let pruned = prune(tmp.path(), &parsed(&own[2])).unwrap();

    assert_eq!(deleted_names(&pruned), Vec::<String>::new());
    assert_eq!(names_in(&sub), sorted(in_sub));
    assert_eq!(names_in(other.path()), sorted(in_other));
}

#[test]
fn prune_newest_and_backups_in_fail_for_a_folder_that_does_not_exist() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("missing");
    assert!(prune(&missing, &parsed(&interval(1, 10))).is_err());
    assert!(newest(&missing).is_err());
    assert!(backups_in(&missing, BackupKind::Interval).is_err());
}

#[test]
fn backups_in_lists_only_regular_files_of_that_kind() {
    let tmp = tempfile::tempdir().unwrap();
    let wanted = [interval(1, 10), interval(2, 10)];
    write_all(tmp.path(), &wanted);
    write(tmp.path(), &name("2026-12-01_10-00-00+0100", "manual"));
    write(tmp.path(), "notes.txt");
    fs::create_dir(tmp.path().join(interval(3, 10))).unwrap();

    let found = backups_in(tmp.path(), BackupKind::Interval).unwrap();

    let names: Vec<String> = sorted(found.iter().map(|(n, _)| n.file_name()).collect());
    assert_eq!(names, sorted(wanted.to_vec()));
    for (n, path) in &found {
        assert_eq!(path, &tmp.path().join(n.file_name()));
    }
}

#[test]
fn newest_is_the_newest_of_any_kind_by_instant_then_n() {
    let tmp = tempfile::tempdir().unwrap();
    write(tmp.path(), &name("2026-12-19_10-00-00+0100", "interval"));
    write(tmp.path(), &name("2026-12-19_12-00-00+0100", "exit"));
    write(tmp.path(), &name("2026-12-19_11-00-00+0100", "manual"));
    // The pre-update file is the same instant as the exit file in another offset; N breaks the tie with exit-2.
    write(tmp.path(), &name("2026-12-19_11-00-00+0000", "pre-update"));
    write(tmp.path(), "oh3-backup_2026-12-31_10-00-00+0100_interval Kopie.sqlite3");
    let expected = "oh3-backup_2026-12-19_12-00-00+0100_exit-2.sqlite3";
    write(tmp.path(), expected);

    let (found, path) = newest(tmp.path()).unwrap().unwrap();

    assert_eq!(found.file_name(), expected);
    assert_eq!(path, tmp.path().join(expected));
}

#[test]
fn newest_of_a_folder_without_backups_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    write(tmp.path(), "notes.txt");
    fs::create_dir(tmp.path().join(interval(1, 10))).unwrap();
    assert!(newest(tmp.path()).unwrap().is_none());
}

fn set_age(path: &Path, now: SystemTime, ago: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(now - ago).unwrap();
}

#[test]
fn only_an_old_temp_file_of_this_app_is_removed() {
    let tmp = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let hour = Duration::from_hours(1);
    let old_temp = BackupName::parse(&interval(1, 10)).unwrap().temp_name();
    let fresh_temp = BackupName::parse(&interval(2, 10)).unwrap().temp_name();
    let future_temp = BackupName::parse(&interval(3, 10)).unwrap().temp_name();
    let boundary_temp = BackupName::parse(&interval(4, 10)).unwrap().temp_name();
    let foreign = ".something.tmp.nosync";
    let real_backup = interval(5, 10);
    for n in [&old_temp, &fresh_temp, &future_temp, &boundary_temp] {
        write(tmp.path(), n);
    }
    write(tmp.path(), foreign);
    write(tmp.path(), &real_backup);
    set_age(&tmp.path().join(&old_temp), now, 2 * hour);
    set_age(&tmp.path().join(&fresh_temp), now, Duration::from_secs(60));
    fs::File::options()
        .write(true)
        .open(tmp.path().join(&future_temp))
        .unwrap()
        .set_modified(now + hour)
        .unwrap();
    set_age(&tmp.path().join(&boundary_temp), now, hour);
    set_age(&tmp.path().join(foreign), now, 2 * hour);
    set_age(&tmp.path().join(&real_backup), now, 2 * hour);

    let removed = remove_stale_temps(tmp.path(), now, hour).unwrap();

    assert_eq!(removed, vec![tmp.path().join(&old_temp)]);
    assert_eq!(
        names_in(tmp.path()),
        sorted(vec![
            fresh_temp,
            future_temp,
            boundary_temp,
            foreign.to_string(),
            real_backup
        ])
    );
}

#[test]
fn removing_stale_temps_fails_for_a_folder_that_does_not_exist() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(remove_stale_temps(&tmp.path().join("missing"), SystemTime::now(), Duration::ZERO).is_err());
}

#[cfg(unix)]
#[test]
fn a_file_with_a_name_that_is_not_utf8_is_skipped_by_every_function() {
    use std::os::unix::ffi::OsStrExt;

    let tmp = tempfile::tempdir().unwrap();
    let odd = std::ffi::OsStr::from_bytes(b"oh3-backup_\xff.sqlite3");
    fs::write(tmp.path().join(odd), b"x").unwrap();
    let files: Vec<String> = (1..=13).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &files);

    let pruned = prune(tmp.path(), &parsed(&files[12])).unwrap();

    assert_eq!(deleted_names(&pruned), vec![files[0].clone()]);
    assert!(tmp.path().join(odd).exists());
    assert_eq!(backups_in(tmp.path(), BackupKind::Interval).unwrap().len(), 12);
    assert_eq!(
        remove_stale_temps(tmp.path(), SystemTime::now(), Duration::ZERO).unwrap(),
        Vec::<std::path::PathBuf>::new()
    );
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_deleted_is_reported_and_the_others_are_still_tried() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let files: Vec<String> = (1..=15).map(|d| interval(d, 10)).collect();
    write_all(tmp.path(), &files);
    // A folder without write permission refuses every delete (the tests do not run as root).
    fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o555)).unwrap();

    let pruned = prune(tmp.path(), &parsed(&files[14])).unwrap();

    fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o755)).unwrap();
    let mut failed: Vec<String> = pruned
        .failed
        .iter()
        .map(|(path, _)| path.file_name().unwrap().to_str().unwrap().to_string())
        .collect();
    failed.sort();
    assert_eq!(failed, sorted(files[..3].to_vec()));
    assert_eq!(deleted_names(&pruned), Vec::<String>::new());
    assert_eq!(names_in(tmp.path()), sorted(files));
}

/// A zoned time with a sub-second part, as `ZonedDateTime::now()` gives.
fn at_with_nanos(hour: i8, minute: i8) -> jiff::ZonedDateTime {
    date(2026, 12, 19)
        .at(hour, minute, 5, 123_456_789)
        .in_tz("Europe/Berlin")
        .unwrap()
}

/// Writes the file a backup of `just_written` would be: the name the app made, as a file in the folder.
fn write_just_written(folder: &Path, just_written: &BackupName) {
    write(folder, &just_written.file_name());
}

#[test]
fn the_only_exit_backup_written_at_a_time_with_nanoseconds_survives_its_own_prune() {
    let tmp = tempfile::tempdir().unwrap();
    let older = name("2026-12-18_10-00-00+0100", "exit");
    write(tmp.path(), &older);
    let just_written = BackupName::new(&at_with_nanos(14, 0), BackupKind::Exit);
    write_just_written(tmp.path(), &just_written);

    let pruned = prune(tmp.path(), &just_written).unwrap();

    assert_eq!(deleted_names(&pruned), vec![older]);
    assert_eq!(names_in(tmp.path()), vec![just_written.file_name()]);
}

#[test]
fn an_interval_file_written_at_a_time_with_nanoseconds_by_a_clock_set_back_survives_its_own_prune() {
    let tmp = tempfile::tempdir().unwrap();
    let existing: Vec<String> = (4..=15).map(|h| interval(19, h)).collect();
    write_all(tmp.path(), &existing);
    // 03:00:05 is older than every existing file: only the written file's own place keeps it.
    let just_written = BackupName::new(&at_with_nanos(3, 0), BackupKind::Interval);
    write_just_written(tmp.path(), &just_written);

    let pruned = prune(tmp.path(), &just_written).unwrap();

    let mut expected = existing[1..].to_vec();
    expected.push(just_written.file_name());
    assert_eq!(deleted_names(&pruned), vec![existing[0].clone()]);
    assert_eq!(names_in(tmp.path()), sorted(expected));
}
