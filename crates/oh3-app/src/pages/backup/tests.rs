//! View tests of the Backup tab: its rows, buttons, interval and status line. The fixture here draws the tab alone, the
//! way `planning::show` is tested on the app; `pick_tests` and `focus_tests` use it too.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::BackupInterval;
use oh3_storage::{BACKUP_DIR_NAME, BackupKind, BackupName};
use oh3_ui::settings::BackupSettings;
use rstest::rstest;

use super::*;
use crate::app::backup_status::LastBackup;
use crate::pickers::Picker;

pub(super) type TabHarness = Harness<'static, Fixture>;

/// What the tab is drawn with, and every non-empty answer it gave.
pub(super) struct Fixture {
    pub(super) status: BackupStatus,
    pub(super) settings: BackupSettings,
    pub(super) tab: BackupTabState,
    /// The changes the tab reported, one per frame that had any; the settings are applied to `settings` at once, as the
    /// app does.
    pub(super) seen: Vec<BackupChanges>,
    /// The data folder, kept alive for the test.
    pub(super) data: tempfile::TempDir,
}

impl Fixture {
    pub(super) fn default_folder(&self) -> PathBuf {
        self.data.path().join(BACKUP_DIR_NAME)
    }
}

/// A picker that answers `answer` at once.
pub(super) fn answering(answer: Option<PathBuf>) -> Picker {
    Arc::new(move |_| answer.clone())
}

/// A runner that records the folders it is asked to show.
pub(super) fn recording() -> (crate::reveal::Runner, Arc<Mutex<Vec<PathBuf>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    (
        Arc::new(move |folder: &Path| record.lock().unwrap().push(folder.to_owned())),
        seen,
    )
}

/// The tab in `locale`, drawn with `settings` and `status`, whose dialog is `picker` and whose file manager is `runner`.
pub(super) fn tab_with(
    locale: &str,
    settings: BackupSettings,
    status: BackupStatus,
    picker: Picker,
    runner: crate::reveal::Runner,
) -> TabHarness {
    rust_i18n::set_locale(locale);
    let data = tempfile::tempdir().unwrap();
    let fixture = Fixture {
        status,
        settings,
        tab: BackupTabState::new(data.path().to_owned(), picker, runner),
        seen: Vec::new(),
        data,
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, fixture: &mut Fixture| {
                let changes = show(
                    ui,
                    BackupView {
                        status: &fixture.status,
                        settings: &fixture.settings,
                        tab: &mut fixture.tab,
                    },
                );
                if let Some(new) = &changes.settings {
                    fixture.settings = new.clone();
                }
                if changes != BackupChanges::default() {
                    fixture.seen.push(changes);
                }
            },
            fixture,
        );
    harness.run();
    harness
}

/// The German tab with the default folder, the hourly interval and no backup yet.
pub(super) fn tab() -> TabHarness {
    tab_in("de", BackupStatus::default())
}

pub(super) fn tab_in(locale: &str, status: BackupStatus) -> TabHarness {
    let (runner, _) = recording();
    tab_with(locale, BackupSettings::default(), status, answering(None), runner)
}

/// Runs frames until `done` holds: an answer from a thread comes between frames. Panics after 5 s.
pub(super) fn settle(harness: &mut TabHarness, mut done: impl FnMut(&TabHarness) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.run();
        if done(harness) {
            return;
        }
        assert!(Instant::now() < deadline, "no answer in 5 s");
        std::thread::sleep(Duration::from_millis(1));
    }
}

pub(super) fn is_disabled(harness: &TabHarness, name: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, name)
        .accesskit_node()
        .is_disabled()
}

/// Whether a node named `label` is on the screen.
/// The name of the button that shows the folder in the file manager, on this OS and in `locale`.
pub(super) fn reveal_name(locale: &str) -> &'static str {
    match (cfg!(target_os = "macos"), locale) {
        (true, "de") => "Im Finder zeigen",
        (true, _) => "Show in Finder",
        (false, "de") => "Ordner öffnen",
        (false, _) => "Open folder",
    }
}

/// The Berlin wall clock `y-m-d h:min` as a zoned time.
pub(super) fn berlin(y: i16, m: i8, d: i8, h: i8, min: i8) -> jiff::ZonedDateTime {
    date(y, m, d).at(h, min, 0, 0).in_tz("Europe/Berlin").unwrap()
}

pub(super) fn name_of(kind: BackupKind) -> BackupName {
    BackupName::new(&berlin(2026, 12, 18, 18, 5), kind)
}

pub(super) fn status_of(last: Option<LastBackup>) -> BackupStatus {
    let mut status = BackupStatus::default();
    status.last = last;
    status
}

pub(super) fn has(harness: &TabHarness, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

#[rstest]
#[case::de(
    "de",
    "Sicherungsordner",
    "Ordner wählen …",
    "Standard",
    "Automatisch sichern",
    "Jetzt sichern"
)]
#[case::en(
    "en",
    "Backup folder",
    "Choose folder …",
    "Default",
    "Back up automatically",
    "Back up now"
)]
fn the_tab_shows_all_its_rows(
    #[case] locale: &str,
    #[case] folder: &str,
    #[case] choose: &str,
    #[case] default: &str,
    #[case] interval: &str,
    #[case] now: &str,
) {
    let harness = tab_in(locale, BackupStatus::default());

    harness.get_by_label(folder);
    for button in [choose, default, reveal_name(locale), now] {
        harness.get_by_role_and_label(Role::Button, button);
    }
    harness.get_by_label(interval);
    let segments = match locale {
        "de" => ["Aus", "15 Min.", "30 Min.", "1 Std.", "2 Std.", "4 Std."],
        _ => ["Off", "15 min", "30 min", "1 h", "2 h", "4 h"],
    };
    for segment in segments {
        harness.get_by_role_and_label(Role::Button, segment);
    }
    harness.get_by_label_contains(if locale == "de" {
        "Noch keine Sicherung"
    } else {
        "No backup in"
    });
    harness.get_by_label_contains(if locale == "de" {
        "manuelle Sicherungen bleiben alle."
    } else {
        "manual backups are all kept."
    });
}

#[rstest]
#[case::german(
    "de",
    "Die App sichert die Daten in diesen Ordner: im gewählten Abstand, wenn sich etwas geändert hat, beim Beenden und vor jedem Update der Daten. Sie behält die letzten {interval} Sicherungen im gewählten Abstand und die letzte vom Beenden; manuelle Sicherungen bleiben alle."
)]
#[case::english(
    "en",
    "The app backs up the data into this folder: at the chosen interval when something changed, on exit, and before every update of the data. It keeps the last {interval} interval backups and the last one from exit; manual backups are all kept."
)]
fn the_explanation_is_the_whole_text_with_the_numbers_the_retention_keeps(#[case] locale: &str, #[case] text: &str) {
    assert_eq!(BackupKind::Exit.keep(), Some(1), "the explanation says 'the last one'");
    let harness = tab_in(locale, BackupStatus::default());

    let interval = BackupKind::Interval.keep().unwrap().to_string();
    harness.get_by_label(&text.replace("{interval}", &interval));
}

#[test]
fn the_rows_are_in_order_from_the_folder_to_the_explanation() {
    let harness = tab();

    let top = |label: &str| harness.get_by_label_contains(label).rect().top();
    let order = [
        top("Sicherungsordner"),
        top("Standard: "),
        harness
            .get_by_role_and_label(Role::Button, "Ordner wählen …")
            .rect()
            .top(),
        top("Automatisch sichern"),
        harness.get_by_role_and_label(Role::Button, "Aus").rect().top(),
        harness
            .get_by_role_and_label(Role::Button, "Jetzt sichern")
            .rect()
            .top(),
        top("Noch keine Sicherung"),
        top("Die App sichert"),
    ];
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
}

#[rstest]
#[case::de("de", "Standard: ")]
#[case::en("en", "Default: ")]
fn the_default_folder_is_written_with_a_word_before_its_path(#[case] locale: &str, #[case] word: &str) {
    let harness = tab_in(locale, BackupStatus::default());

    let path = harness.state().default_folder();
    harness.get_by_label(&format!("{word}{}", path.display()));
}

#[test]
fn a_picked_folder_is_shown_as_its_path_alone() {
    let (runner, _) = recording();
    let harness = tab_with(
        "de",
        BackupSettings {
            folder: Some(PathBuf::from("/Users/studio/iCloud/Sicherung")),
            ..BackupSettings::default()
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );

    harness.get_by_label("/Users/studio/iCloud/Sicherung");
    assert!(harness.query_by_label_contains("Standard: ").is_none());
}

#[test]
fn the_default_button_is_disabled_on_the_default_folder_and_resets_a_picked_one() {
    let (runner, _) = recording();
    let on_default = tab();
    let mut picked = tab_with(
        "de",
        BackupSettings {
            folder: Some(PathBuf::from("/x/y")),
            interval: BackupInterval::Hours4,
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );

    assert!(is_disabled(&on_default, "Standard"), "enabled on the default folder");
    assert!(!is_disabled(&picked, "Standard"), "disabled on a picked folder");
    picked.get_by_role_and_label(Role::Button, "Standard").click();
    picked.run();

    assert_eq!(
        picked.state().seen,
        [BackupChanges {
            settings: Some(BackupSettings {
                folder: None,
                interval: BackupInterval::Hours4
            }),
            now: false
        }]
    );
}

#[test]
fn choosing_an_interval_sends_it_with_the_folder_and_marks_it() {
    let (runner, _) = recording();
    let mut harness = tab_with(
        "de",
        BackupSettings {
            folder: Some(PathBuf::from("/x/y")),
            interval: BackupInterval::Hour1,
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );
    let selected = |harness: &TabHarness, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .toggled()
            == Some(Toggled::True)
    };
    assert!(selected(&harness, "1 Std."), "setup");

    harness.get_by_role_and_label(Role::Button, "2 Std.").click();
    harness.run();

    assert_eq!(
        harness.state().seen,
        [BackupChanges {
            settings: Some(BackupSettings {
                folder: Some(PathBuf::from("/x/y")),
                interval: BackupInterval::Hours2
            }),
            now: false
        }]
    );
    assert!(selected(&harness, "2 Std.") && !selected(&harness, "1 Std."));
}

#[test]
fn choosing_the_current_interval_sends_nothing() {
    let mut harness = tab();

    harness.get_by_role_and_label(Role::Button, "1 Std.").click();
    harness.run();

    assert_eq!(harness.state().seen, []);
}

#[test]
fn back_up_now_sends_now_and_no_settings() {
    let mut harness = tab();

    harness.get_by_role_and_label(Role::Button, "Jetzt sichern").click();
    harness.run();

    assert_eq!(
        harness.state().seen,
        [BackupChanges {
            settings: None,
            now: true
        }]
    );
}

#[rstest]
#[case::de("de", "Jetzt sichern", "Wird gesichert …")]
#[case::en("en", "Back up now", "Backing up …")]
fn while_a_backup_runs_the_button_is_disabled_reads_so_and_keeps_its_width(
    #[case] locale: &str,
    #[case] idle: &str,
    #[case] busy: &str,
) {
    let mut harness = tab_in(locale, BackupStatus::default());
    let width = |harness: &TabHarness, name: &str| harness.get_by_role_and_label(Role::Button, name).rect().width();
    let idle_width = width(&harness, idle);
    assert!(!is_disabled(&harness, idle), "setup: enabled when idle");

    harness.state_mut().status.running = Some(BackupKind::Interval);
    harness.run();

    assert!(is_disabled(&harness, busy), "enabled while running");
    assert!(
        harness.query_by_role_and_label(Role::Button, idle).is_none(),
        "old text"
    );
    assert_eq!(width(&harness, busy), idle_width);
}

/// The colour of the first glyph of the text `text` painted in the last frame.
pub(super) fn text_color(harness: &TabHarness, text: &str) -> egui::Color32 {
    let found: Vec<_> = oh3_ui::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rows[0].row.visuals.mesh.vertices[0].color)
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text:?} painted {found:?}");
    found[0]
}

#[test]
fn the_debug_text_names_the_data_folder() {
    let harness = tab();

    let text = format!("{:?}", harness.state().tab);

    assert!(
        text.contains(&harness.state().data.path().display().to_string()),
        "{text}"
    );
}
