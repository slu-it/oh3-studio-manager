//! The confirmation before a restore replaces all data with a backup: names the file and what happens, and Cancel is the
//! default and has the focus (`docs/safety.md`, ADR 0024).

use std::path::PathBuf;

use egui::{Id, Key, Modal, RichText};
use oh3_ui::widgets::keys::drop_presses;
use rust_i18n::t;

use super::buttons::{Choice, Look, button_row};

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Space between the dialog's edge and its content.
const PADDING: f32 = 20.0;

/// What the user did with the confirmation this frame.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum RestoreStep {
    Open,
    Cancelled,
    Confirmed(PathBuf),
}

/// An open confirmation to restore `path`; `label` says which backup it is.
#[derive(Debug)]
pub(super) struct ConfirmRestore {
    path: PathBuf,
    label: String,
    /// Whether the dialog has been drawn: its first frame still holds the key that may have opened it.
    drawn: bool,
}

impl ConfirmRestore {
    pub(super) fn new(path: PathBuf, label: String) -> Self {
        Self {
            path,
            label,
            drawn: false,
        }
    }

    /// Draws the dialog. In its first frame Cancel takes the focus; the Enter that may have opened it, and every repeat
    /// of a held one, is not for a button.
    pub(super) fn show(&mut self, ctx: &egui::Context) -> RestoreStep {
        let opening = !self.drawn;
        self.drawn = true;
        ctx.input_mut(|input| drop_presses(input, &[Key::Enter], !opening));
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let mut step = RestoreStep::Open;
        let response = Modal::new(Id::unique("confirm_restore")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH - 2.0 * PADDING);
            ui.label(RichText::new(t!("backup.restore_title")).heading().strong());
            ui.label(self.label.as_str());
            ui.label(t!("backup.restore_text"));
            ui.add_space(ui.spacing().item_spacing.y);
            // The default answer is the harmless one, so it is the emphasised one.
            let cancel = Choice::new(t!("action.cancel"), Look::Emphasised);
            let restore = Choice::new(t!("backup.restore_confirm"), Look::Destructive);
            let (cancel, restore) = button_row(ui, &cancel, &restore);
            if opening {
                cancel.request_focus();
            }
            if cancel.clicked() {
                step = RestoreStep::Cancelled;
            }
            if restore.clicked() {
                step = RestoreStep::Confirmed(self.path.clone());
            }
        });
        if step == RestoreStep::Open && super::escape_pressed(ctx, &response) {
            step = RestoreStep::Cancelled;
        }
        step
    }
}
