use super::*;
use rstest::rstest;
use std::io::{Error, ErrorKind};

fn default_folder() -> BackupTarget {
    BackupTarget::Default(PathBuf::from("/data/backups"))
}

fn picked_folder() -> BackupTarget {
    BackupTarget::Picked(PathBuf::from("/Volumes/Cloud/OH3"))
}

#[rstest]
#[case::default_folder_not_made_yet(default_folder(), ErrorKind::NotFound, false)]
#[case::picked_folder_missing(picked_folder(), ErrorKind::NotFound, true)]
#[case::default_folder_unreadable(default_folder(), ErrorKind::PermissionDenied, true)]
#[case::picked_folder_unreadable(picked_folder(), ErrorKind::PermissionDenied, true)]
fn only_a_default_folder_not_made_yet_is_read_without_a_warning(
    #[case] target: BackupTarget,
    #[case] kind: ErrorKind,
    #[case] warns: bool,
) {
    assert_eq!(warns_about(&target, &Error::from(kind)), warns);
}
