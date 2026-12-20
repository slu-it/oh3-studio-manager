//! The Backup tab of the Configuration page: the backup folder, the interval, "Back up now" and what the last backup
//! came to (ADR 0024). The page only reports what the user chose: the app sends it to the backup thread. The folder
//! dialog and "Show in Finder" run on threads of their own (`pickers`, `reveal`).

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Id, Key, Label, Response, RichText};
use egui_phosphor::regular::{ARROW_COUNTER_CLOCKWISE, CLOCK_COUNTER_CLOCKWISE, FLOPPY_DISK, FOLDER, FOLDER_OPEN};
use jiff::Timestamp;
use oh3_core::{BackupInterval, local};
use oh3_storage::{BackupKind, BackupName, default_backup_dir};
use oh3_ui::format;
use oh3_ui::settings::BackupSettings;
use oh3_ui::widgets::{keys, segmented};
use rust_i18n::t;

use super::{placed_action, placed_action_reserving};

use crate::app::backup_status::{BackupStatus, LastBackup};
use crate::pickers::{Picker, PickerState, Refusal};
use crate::reveal::{Revealed, Runner, reveal};

/// What the user chose in one frame.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct BackupChanges {
    /// The new folder and interval, when either changed.
    pub(crate) settings: Option<BackupSettings>,
    /// "Back up now" was clicked.
    pub(crate) now: bool,
}

/// What is said under the folder's buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Notice {
    /// The last pick was refused.
    Refused(Refusal),
    /// "Show in Finder" found no picked folder.
    NotFound(PathBuf),
}

/// What the tab keeps between frames: the folder dialog, the reveal thread's answer and what was said last.
pub(crate) struct BackupTabState {
    /// The data folder: the default backup folder and the staging folder are in it.
    data_dir: PathBuf,
    picker: PickerState,
    runner: Runner,
    reveal: Option<Receiver<Revealed>>,
    notice: Option<Notice>,
    /// The backup file the dialog returned, for the app to take and confirm.
    restore_pick: Option<PathBuf>,
}

impl fmt::Debug for BackupTabState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BackupTabState")
            .field("data_dir", &self.data_dir)
            .field("picker", &self.picker)
            .field("notice", &self.notice)
            .finish_non_exhaustive()
    }
}

impl BackupTabState {
    /// The tab for the data folder `data_dir`, with the dialog and the file manager command the OS has.
    pub(crate) fn real(data_dir: PathBuf) -> Self {
        Self::new(data_dir, crate::pickers::real_picker(), crate::reveal::real_runner())
    }

    /// A tab whose dialog never answers and whose file manager does nothing, on no data folder: for app tests that do not
    /// look at the Backup tab.
    #[cfg(test)]
    pub(crate) fn inert() -> Self {
        Self::new(PathBuf::new(), Arc::new(|_| None), Arc::new(|_| {}))
    }

    /// The tab with `picker` for the dialog and `runner` for the file manager: tests pass fakes.
    pub(crate) fn new(data_dir: PathBuf, picker: Picker, runner: Runner) -> Self {
        Self {
            data_dir,
            picker: PickerState::new(picker),
            runner,
            reveal: None,
            notice: None,
            restore_pick: None,
        }
    }

    /// A tab on which the user has just picked `file` (app tests that look at what the app does with it).
    #[cfg(test)]
    pub(crate) fn with_restore_pick(mut self, file: PathBuf) -> Self {
        self.restore_pick = Some(file);
        self
    }

    /// The backup file the user picked since the last call, which the app asks to confirm.
    pub(crate) fn take_restore_pick(&mut self) -> Option<PathBuf> {
        self.restore_pick.take()
    }

    /// The folder backups go to when none is picked.
    pub(crate) fn default_folder(&self) -> PathBuf {
        default_backup_dir(&self.data_dir)
    }
}

/// What the tab reads: the backup thread's status and the settings the user last chose, and what it keeps.
#[derive(Debug)]
pub(crate) struct BackupView<'a> {
    pub(crate) status: &'a BackupStatus,
    pub(crate) settings: &'a BackupSettings,
    pub(crate) tab: &'a mut BackupTabState,
}

/// Draws the tab; returns what the user chose. A dialog's answer and the reveal thread's arrive between frames and are
/// taken in first. The buttons have fixed ids, so that the focus stays on one while the lines around it change length.
pub(crate) fn show(ui: &mut egui::Ui, view: BackupView<'_>) -> BackupChanges {
    // In a small window the rows below the fold scroll into view; everything that takes the focus keeps it in view.
    egui::ScrollArea::vertical()
        .id_salt("backup-scroll")
        .auto_shrink(false)
        .show(ui, |ui| rows(ui, view))
        .inner
}

/// The rows of the tab.
fn rows(ui: &mut egui::Ui, view: BackupView<'_>) -> BackupChanges {
    let BackupView { status, settings, tab } = view;
    let mut new = settings.clone();
    take_answers(tab, &mut new);

    // What is drawn is the settings as this frame changed them, so that an answer shows at once.
    let current = new.clone();
    let default_folder = tab.default_folder();
    let path = match &current.folder {
        None => t!("backup.default_folder", path = default_folder.display().to_string()).into_owned(),
        Some(folder) => folder.display().to_string(),
    };
    super::configuration::row(ui, &t!("backup.folder"), |ui| ui.add(Label::new(path).wrap()));
    folder_buttons(ui, &current, &mut new, tab, &default_folder);
    if new.folder != settings.folder {
        // A line about the old folder does not belong to the new one.
        tab.notice = None;
    }
    // The buttons have ids of their own: the line coming and going moves none of them.
    if let Some(notice) = &tab.notice {
        let text = RichText::new(notice.text()).color(ui.visuals().error_fg_color);
        ui.add(Label::new(text).wrap());
    }

    let mut interval = settings.interval;
    let options = BackupInterval::ALL.map(|interval| (interval, interval_label(interval)));
    super::configuration::row(ui, &t!("backup.interval"), |ui| {
        segmented::show(ui, "backup-interval", &options, &mut interval)
    });
    new.interval = interval;

    ui.add_space(ui.spacing().item_spacing.y);
    let running = status.running.is_some();
    let (idle, busy) = (t!("backup.now").into_owned(), t!("backup.running").into_owned());
    let (text, other) = if running { (&busy, &idle) } else { (&idle, &busy) };
    let now = placed_action_reserving(ui, Id::unique("backup-now"), !running, FLOPPY_DISK, text, other);
    let now = clicked(ui, &now);

    // A pick is one dialog at a time, and a backup or a restore under way holds the database.
    let restore_free = !running && !tab.picker.is_pending() && !status.restoring;
    let restore = placed_action(
        ui,
        Id::unique("backup-restore"),
        restore_free,
        CLOCK_COUNTER_CLOCKWISE,
        &t!("backup.restore"),
    );
    if clicked(ui, &restore) {
        tab.picker
            .start_file_pick(ui.ctx(), settings.folder.clone(), tab.data_dir.clone());
    }

    let (line, failed) = status_line(status.last.as_ref());
    ui.add_space(ui.spacing().item_spacing.y);
    let line = RichText::new(line);
    ui.add(
        Label::new(if failed {
            line.color(ui.visuals().error_fg_color)
        } else {
            line.weak()
        })
        .wrap(),
    );
    ui.add_space(ui.spacing().item_spacing.y);
    // The text says "the last one" for the exit backups; `the_explanation_is_the_whole_text…` pins that to `keep()`.
    let interval = BackupKind::Interval.keep().unwrap_or_default();
    let explanation = t!("backup.explanation", interval = interval);
    ui.add(Label::new(RichText::new(explanation).weak()).wrap());

    BackupChanges {
        settings: (new != *settings).then_some(new),
        now,
    }
}

/// Takes in what the dialog and the reveal thread answered since the last frame.
fn take_answers(tab: &mut BackupTabState, new: &mut BackupSettings) {
    if let Some(file) = tab.picker.poll_file() {
        tab.restore_pick = Some(file);
    }
    match tab.picker.poll() {
        Some(Ok(folder)) => {
            tab.notice = None;
            new.folder = folder;
        }
        Some(Err(refusal)) => tab.notice = Some(Notice::Refused(refusal)),
        None => {}
    }
    let answer = tab.reveal.as_ref().map(Receiver::try_recv);
    match answer {
        Some(Ok(Revealed::NotFound(folder))) => {
            // An answer about a folder that is no longer the current one is stale.
            if new.folder.as_ref() == Some(&folder) {
                tab.notice = Some(Notice::NotFound(folder));
            }
            tab.reveal = None;
        }
        Some(Ok(Revealed::Shown)) => {
            tab.notice = None;
            tab.reveal = None;
        }
        Some(Err(TryRecvError::Disconnected)) => tab.reveal = None,
        Some(Err(TryRecvError::Empty)) | None => {}
    }
}

/// The row of "Choose folder …", "Default" and "Show in Finder".
fn folder_buttons(
    ui: &mut egui::Ui,
    settings: &BackupSettings,
    new: &mut BackupSettings,
    tab: &mut BackupTabState,
    default_folder: &Path,
) {
    ui.horizontal_wrapped(|ui| {
        let pending = tab.picker.is_pending();
        let choose = placed_action(
            ui,
            Id::unique("backup-choose"),
            !pending,
            FOLDER_OPEN,
            &t!("backup.choose"),
        );
        if clicked(ui, &choose) {
            tab.picker
                .start_folder_pick(ui.ctx(), settings.folder.clone(), tab.data_dir.clone());
        }
        let use_default = placed_action(
            ui,
            Id::unique("backup-default"),
            settings.folder.is_some(),
            ARROW_COUNTER_CLOCKWISE,
            &t!("backup.use_default"),
        );
        if clicked(ui, &use_default) {
            new.folder = None;
        }
        let name = if cfg!(target_os = "macos") {
            t!("backup.reveal_finder")
        } else {
            t!("backup.reveal_folder")
        };
        let show_in = placed_action(ui, Id::unique("backup-reveal"), true, FOLDER, &name);
        if clicked(ui, &show_in) {
            let (folder, make) = match &settings.folder {
                Some(folder) => (folder.clone(), false),
                None => (default_folder.to_owned(), true),
            };
            tab.reveal = reveal(folder, make, Arc::clone(&tab.runner), ui.ctx());
        }
    });
}

/// Whether `response` was clicked, not by the repeat of a held Space or Enter: a held key would otherwise click once per
/// repeat.
pub(super) fn clicked(ui: &egui::Ui, response: &Response) -> bool {
    let held = response.has_focus()
        && ui.input(|input| keys::repeated(input, Key::Space) || keys::repeated(input, Key::Enter));
    response.clicked() && !held
}

impl Notice {
    fn text(&self) -> String {
        match self {
            Notice::Refused(Refusal::NotUtf8) => t!("backup.refused_not_utf8").into_owned(),
            Notice::Refused(Refusal::Staging) => t!("backup.refused_staging").into_owned(),
            Notice::NotFound(folder) => t!("backup.not_found", path = folder.display().to_string()).into_owned(),
        }
    }
}

fn interval_label(interval: BackupInterval) -> String {
    match interval {
        BackupInterval::Off => t!("backup.interval_off"),
        BackupInterval::Minutes15 => t!("backup.interval_15"),
        BackupInterval::Minutes30 => t!("backup.interval_30"),
        BackupInterval::Hour1 => t!("backup.interval_60"),
        BackupInterval::Hours2 => t!("backup.interval_120"),
        BackupInterval::Hours4 => t!("backup.interval_240"),
    }
    .into_owned()
}

/// The status line's text and whether it is an error.
fn status_line(last: Option<&LastBackup>) -> (String, bool) {
    match last {
        Some(LastBackup::Written(name) | LastBackup::Found(name)) => (
            t!(
                "backup.last",
                when = when(name.instant()),
                kind = kind_word(name.kind())
            )
            .into_owned(),
            false,
        ),
        Some(LastBackup::Unchanged(at)) => {
            let (_, minutes) = local(*at);
            (
                t!("backup.unchanged", time = format::clock(minutes)).into_owned(),
                false,
            )
        }
        Some(LastBackup::Restored(name)) => (t!("backup.restored", name = name.as_str()).into_owned(), false),
        Some(LastBackup::Failed { detail, at, .. }) => (
            t!("backup.failed", when = when(*at), detail = detail.as_str()).into_owned(),
            true,
        ),
        None => (t!("backup.none").into_owned(), false),
    }
}

/// The first line of the restore confirmation for `file`: "Sicherung vom `when` (`kind`)" when the name is one of the
/// app's backups, else "Datei: `name`".
pub(crate) fn restore_label(file: &Path) -> String {
    let name = file
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    match BackupName::parse(&name) {
        Some(parsed) => t!(
            "backup.restore_what",
            when = when(parsed.instant()),
            kind = kind_word(parsed.kind())
        )
        .into_owned(),
        None => t!("backup.restore_file", name = name).into_owned(),
    }
}

/// The Berlin time of `at` as "Fr., 18.12.2026, 18:05".
pub(super) fn when(at: Timestamp) -> String {
    let (date, minutes) = local(at);
    format!("{}, {}", format::table_day(date), format::clock(minutes))
}

fn kind_word(kind: BackupKind) -> String {
    match kind {
        BackupKind::Interval => t!("backup.kind_interval"),
        BackupKind::Manual => t!("backup.kind_manual"),
        BackupKind::Exit => t!("backup.kind_exit"),
        BackupKind::PreUpdate => t!("backup.kind_pre_update"),
        BackupKind::PreRestore => t!("backup.kind_pre_restore"),
    }
    .into_owned()
}

#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod pick_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wiring_tests;
