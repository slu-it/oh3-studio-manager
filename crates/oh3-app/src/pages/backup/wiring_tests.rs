//! The Backup tab on the whole app: the sidebar opens it, what the thread reports shows, what the user chose reaches the
//! thread.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::BackupInterval;
use oh3_storage::{BackupKind, BackupName};
use oh3_ui::backup::{BackupCommand, BackupEvent, Backups, FakeBackupThread};
use oh3_ui::settings::BackupSettings;
use oh3_ui::store::Store;

use crate::app::OH3App;
use crate::test_support::{click, test_harness};

fn app_on_the_tab() -> (Harness<'static, OH3App>, FakeBackupThread) {
    rust_i18n::set_locale("de");
    let (store, _worker) = Store::fake();
    let (backups, thread) = Backups::fake();
    let mut harness = test_harness(OH3App::with_backups(store, backups));
    harness.run();
    click(&mut harness, "Einstellungen aufklappen");
    click(&mut harness, "Datensicherung");
    (harness, thread)
}

#[test]
fn the_sidebar_opens_the_tab_and_the_threads_report_shows_in_its_status_line() {
    let (mut harness, thread) = app_on_the_tab();
    harness.get_by_label("Noch keine Sicherung in diesem Ordner.");
    let name = BackupName::new(
        &date(2026, 12, 18).at(18, 5, 0, 0).in_tz("Europe/Berlin").unwrap(),
        BackupKind::Exit,
    );

    thread.emit(BackupEvent::Latest(Some(name)));
    harness.run();

    harness.get_by_label("Letzte Sicherung: Fr., 18.12.2026, 18:05 (beim Beenden)");
}

#[test]
fn a_running_backup_disables_the_button_of_the_tab() {
    let (mut harness, thread) = app_on_the_tab();

    thread.emit(BackupEvent::Running(BackupKind::Interval));
    harness.run();

    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Wird gesichert …")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn back_up_now_and_an_interval_reach_the_backup_thread() {
    let (mut harness, thread) = app_on_the_tab();

    harness.get_by_role_and_label(Role::Button, "Jetzt sichern").click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "4 Std.").click();
    harness.run();

    assert_eq!(
        thread.commands(),
        [
            BackupCommand::Now,
            BackupCommand::SetSettings(BackupSettings {
                folder: None,
                interval: BackupInterval::Hours4
            })
        ]
    );
}

#[test]
fn an_app_on_a_database_shows_the_backups_folder_of_its_data_folder() {
    rust_i18n::set_locale("de");
    let tmp = tempfile::tempdir().unwrap();
    let db = oh3_storage::Database::open_in(tmp.path()).unwrap();
    let app = OH3App::new(
        crate::startup::Startup::Ready(db),
        oh3_ui::settings::Settings::default(),
        BackupSettings::default(),
        None,
        oh3_core::Language::German,
        || {},
    );
    let mut harness = test_harness(app);
    harness.run();

    click(&mut harness, "Einstellungen aufklappen");
    click(&mut harness, "Datensicherung");

    harness.get_by_label(&format!(
        "Standard: {}",
        tmp.path().join(oh3_storage::BACKUP_DIR_NAME).display()
    ));
}

#[test]
fn tabbing_to_back_up_now_at_800_by_500_with_the_error_banner_open_scrolls_it_into_view() {
    rust_i18n::set_locale("de");
    let (store, _worker) = Store::fake();
    let (backups, thread) = Backups::fake();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 500.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(
            |ui, app: &mut OH3App| app.show(ui),
            OH3App::with_backups(store, backups),
        );
    harness.run();
    click(&mut harness, "Einstellungen aufklappen");
    click(&mut harness, "Datensicherung");
    thread.emit(BackupEvent::Failed {
        kind: Some(BackupKind::Manual),
        detail: "word ".repeat(120),
    });
    harness.run();
    let window = harness.ctx.content_rect();
    let now = |harness: &Harness<'static, OH3App>| harness.get_by_role_and_label(Role::Button, "Jetzt sichern").rect();
    assert!(
        now(&harness).bottom() > window.bottom(),
        "setup: the button is below the window before it is reached"
    );
    harness.get_by_role_and_label(Role::Button, "Ordner wählen …").focus();
    harness.run();

    for _ in 0..12 {
        if oh3_ui::test_support::focused_name(&harness).as_deref() == Some("Jetzt sichern") {
            break;
        }
        oh3_ui::test_support::press(&mut harness, egui::Key::Tab);
    }
    harness.run();

    assert_eq!(
        oh3_ui::test_support::focused_name(&harness).as_deref(),
        Some("Jetzt sichern")
    );
    assert!(
        window.contains_rect(now(&harness)),
        "{:?} outside {window:?}",
        now(&harness)
    );
}
