//! Tests of removing the temp files of cut-short backups.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::{interval, names_in, sorted, write};
use crate::backup::name::BackupName;
use crate::backup::retention::remove_stale_temps;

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
