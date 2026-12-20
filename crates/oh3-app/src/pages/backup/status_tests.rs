//! The status line of the Backup tab: its text for each last thing that happened, its colour.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use jiff::Timestamp;
use oh3_storage::{BackupKind, BackupName};
use rstest::rstest;

use super::tests::{berlin, name_of, status_of, tab_in, text_color};
use crate::app::backup_status::LastBackup;

#[rstest]
#[case::written_manual(
    Some(LastBackup::Written(name_of(BackupKind::Manual))),
    "Letzte Sicherung: Fr., 18.12.2026, 18:05 (manuell)"
)]
#[case::found(
    Some(LastBackup::Found(name_of(BackupKind::Interval))),
    "Letzte Sicherung: Fr., 18.12.2026, 18:05 (automatisch)"
)]
#[case::exit(
    Some(LastBackup::Written(name_of(BackupKind::Exit))),
    "Letzte Sicherung: Fr., 18.12.2026, 18:05 (beim Beenden)"
)]
#[case::pre_update(
    Some(LastBackup::Written(name_of(BackupKind::PreUpdate))),
    "Letzte Sicherung: Fr., 18.12.2026, 18:05 (vor Update)"
)]
#[case::pre_restore(
    Some(LastBackup::Written(name_of(BackupKind::PreRestore))),
    "Letzte Sicherung: Fr., 18.12.2026, 18:05 (vor Wiederherstellung)"
)]
#[case::summer_time(
    Some(LastBackup::Written(BackupName::new(&berlin(2026, 10, 20, 9, 7), BackupKind::Manual))),
    "Letzte Sicherung: Di., 20.10.2026, 09:07 (manuell)"
)]
#[case::unchanged(
    Some(LastBackup::Unchanged(berlin(2026, 12, 18, 18, 5).timestamp())),
    "Keine Änderung seit der letzten Sicherung (geprüft 18:05)"
)]
#[case::failed(
    Some(LastBackup::Failed { kind: Some(BackupKind::Manual), detail: "disk full".to_owned(), at: berlin(2026, 12, 18, 18, 5).timestamp() }),
    "Sicherung fehlgeschlagen (Fr., 18.12.2026, 18:05): disk full"
)]
#[case::restored(
    Some(LastBackup::Restored("oh3-backup_x.sqlite3".to_owned())),
    "Wiederhergestellt: oh3-backup_x.sqlite3"
)]
#[case::nothing(None, "Noch keine Sicherung in diesem Ordner.")]
fn the_status_line_reads_the_last_thing_that_happened(#[case] last: Option<LastBackup>, #[case] text: &str) {
    let harness = tab_in("de", status_of(last));

    harness.get_by_role_and_label(Role::Label, text);
}

#[rstest]
#[case::written(
    Some(LastBackup::Written(name_of(BackupKind::Exit))),
    "Last backup: Fri 18 Dec 2026, 18:05 (on exit)"
)]
#[case::unchanged(
    Some(LastBackup::Unchanged(berlin(2026, 12, 18, 18, 5).timestamp())),
    "No change since the last backup (checked 18:05)"
)]
#[case::failed(
    Some(LastBackup::Failed { kind: None, detail: "no folder".to_owned(), at: berlin(2026, 12, 18, 18, 5).timestamp() }),
    "Backup failed (Fri 18 Dec 2026, 18:05): no folder"
)]
#[case::restored(Some(LastBackup::Restored("x.sqlite3".to_owned())), "Restored: x.sqlite3")]
#[case::nothing(None, "No backup in this folder yet.")]
fn the_status_line_reads_in_english(#[case] last: Option<LastBackup>, #[case] text: &str) {
    let harness = tab_in("en", status_of(last));

    harness.get_by_role_and_label(Role::Label, text);
}

#[test]
fn the_time_of_a_utc_instant_is_the_berlin_time() {
    // 23:30 UTC on 17 December is 00:30 on the 18th in Berlin.
    let at: Timestamp = "2026-12-17T23:30:00Z".parse().unwrap();
    let harness = tab_in(
        "de",
        status_of(Some(LastBackup::Failed {
            kind: None,
            detail: "x".to_owned(),
            at,
        })),
    );

    harness.get_by_label("Sicherung fehlgeschlagen (Fr., 18.12.2026, 00:30): x");
}

#[test]
fn a_failed_status_is_in_the_error_colour_and_the_others_are_not() {
    let failed = LastBackup::Failed {
        kind: None,
        detail: "x".to_owned(),
        at: berlin(2026, 12, 18, 18, 5).timestamp(),
    };
    let failed_text = "Sicherung fehlgeschlagen (Fr., 18.12.2026, 18:05): x";
    let ok_text = "Noch keine Sicherung in diesem Ordner.";
    let bad = tab_in("de", status_of(Some(failed)));
    let good = tab_in("de", status_of(None));

    let error = bad.ctx.global_style().visuals.error_fg_color;
    assert_eq!(text_color(&bad, failed_text), error);
    assert_ne!(text_color(&good, ok_text), error);
}
