//! The restore from the app's side (ADR 0024, Restore): the picked file asks to be confirmed, the confirmed one hands the
//! store to the backup thread, and the thread's answer puts a store back or ends in a screen of its own.

use oh3_ui::backup::RestoreOutcome;
use oh3_ui::store::{Failure, FailureKind, Store, StoreCommand};
use rust_i18n::t;

use super::backup_status::GONE_DETAIL;
use super::backup_wiring::BackupParts;
use super::startup_error::StartupError;
use super::website_wiring::WebsiteParts;
use super::{ANSWER_POLL, OH3App, State};

impl OH3App {
    /// Asks to confirm the file the tab returned, and starts the restore the user confirmed. Called once a frame after the
    /// dialogs were drawn, which is where the confirmation is answered.
    pub(super) fn apply_restore_requests(&mut self, ctx: &egui::Context) {
        // A sheet the sidebar opened meanwhile has the window: the pick waits until it is closed.
        if !self.dialogs.is_open()
            && let Some(file) = self.backup_tab.take_restore_pick()
        {
            let label = crate::pages::backup::restore_label(&file);
            self.dialogs.open_restore(file, label);
            ctx.request_repaint();
        }
        if let Some(file) = self.dialogs.take_restore_confirmed() {
            self.start_restore(file);
        }
    }

    /// Hands the store to the backup thread, which restores `file` in place of the database.
    pub(super) fn start_restore(&mut self, file: std::path::PathBuf) {
        // A failure the store reported but the window has not shown goes with the store otherwise.
        self.apply_store_events();
        let Some(backups) = &self.backups else {
            self.last_error = Some(Failure::new(FailureKind::Restore, GONE_DETAIL));
            return;
        };
        let previous = std::mem::replace(&mut self.state, State::Restoring);
        let State::Ready(store) = previous else {
            self.state = previous;
            return;
        };
        match backups.restore(file, store) {
            Ok(()) => self.backup_status.restoring = true,
            Err(store) => {
                self.state = State::Ready(store);
                // The thread is gone: the status says so, but the failure of the restore stays the banner.
                let _ = self.backup_status.thread_gone((self.clock)(), false);
                self.last_error = Some(Failure::new(FailureKind::Restore, GONE_DETAIL));
            }
        }
    }

    /// Takes in the backup thread's answer to the restore.
    pub(super) fn restore_answered(&mut self, outcome: RestoreOutcome) {
        self.backup_status.restoring = false;
        match outcome {
            RestoreOutcome::Done { store, restored, .. } => {
                // No saves to fail: `start_again` drops the sheets and the quick saves with the old session.
                self.start_again(store);
                self.backup_status.restored(restored);
            }
            RestoreOutcome::Refused {
                store,
                detail,
                reopened,
            } => self.restore_refused(store, detail, false, reopened),
            RestoreOutcome::Failed {
                store,
                detail,
                put_back,
            } => self.restore_refused(store, detail, put_back, true),
            RestoreOutcome::Lost { detail, old_data } => {
                self.state = State::Failed(StartupError::RestoreLost { detail, old_data });
            }
        }
    }

    /// The restore changed nothing the page shows: the app goes on with `store` on the old data and says why.
    /// `reopened` says that `store` is a new one: the one handed over was closed, so what waited for its answers never
    /// gets one. A store given back unused still answers its saves.
    fn restore_refused(&mut self, store: Store, detail: String, put_back: bool, reopened: bool) {
        self.state = State::Ready(store);
        if reopened {
            self.drop_what_waits_for_a_replaced_store();
        }
        let detail = if put_back {
            format!("{detail} {}", t!("backup.restore_put_back"))
        } else {
            detail
        };
        self.last_error = Some(Failure::new(FailureKind::Restore, detail));
        if reopened {
            // The new store knows no watch: the calendars and pages would wait for entries for good.
            self.send(StoreCommand::Watch(self.watch));
        }
    }

    /// Ends a restore the backup thread did not answer: it ended while it held the store.
    pub(super) fn restore_cut_off(&mut self) {
        if matches!(self.state, State::Restoring) {
            tracing::error!("the backup thread ended during a restore");
            self.backup_status.restoring = false;
            self.state = State::Failed(StartupError::RestoreCutOff);
        }
    }

    /// The app as if just started on `store`: the lists, the open page and sheets, the watch and the calendars begin
    /// again, as `with_state` has them. What outlives the data stays: the settings, the backup thread and the tab, the
    /// status, the website thread with its status and tab, the upload's settings with the password in memory and a
    /// password load that runs, the clock and the OS language.
    pub(super) fn start_again(&mut self, store: Store) {
        let mut ended = Self::with_state(
            State::Ready(store),
            (BackupParts::without_database(), WebsiteParts::without_database()),
            // The calendars' mode and zoom of this session are in it: the next save writes them.
            self.settings_to_save(),
            self.backup_settings.clone(),
            self.os_language,
            self.clock,
        );
        std::mem::swap(self, &mut ended);
        // `ended` holds the session that is over; the parts that go on come back from it.
        std::mem::swap(&mut self.backups, &mut ended.backups);
        std::mem::swap(&mut self.backup_status, &mut ended.backup_status);
        std::mem::swap(&mut self.backup_tab, &mut ended.backup_tab);
        std::mem::swap(&mut self.website, &mut ended.website);
        std::mem::swap(&mut self.upload, &mut ended.upload);
        #[cfg(test)]
        std::mem::swap(&mut self.page_hook, &mut ended.page_hook);
    }

    /// Draws the layer that blocks the window while the backup thread holds the store.
    pub(super) fn show_restoring(ui: &mut egui::Ui) {
        let frame = egui::Frame::popup(&ui.ctx().global_style()).inner_margin(20.0);
        egui::Modal::new(egui::Id::unique("restoring"))
            .frame(frame)
            .show(ui.ctx(), |ui| {
                ui.label(egui::RichText::new(t!("backup.restoring")).heading().strong());
            });
        // A thread that ended calls no notify, so nothing else would wake the window to see it is gone.
        ui.ctx().request_repaint_after(ANSWER_POLL);
    }
}
