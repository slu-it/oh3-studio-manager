//! The delete confirmation: names what is lost, and Cancel is the default (`docs/safety.md`).

use egui::{Id, Modal, RichText};
use oh3_core::Studio;
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use crate::store::StoreCommand;

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Space between the dialog's edge and its content.
const PADDING: f32 = 20.0;

/// An open confirmation to delete `studio`; the name shown is the one at the moment it opened.
#[derive(Debug)]
pub(super) struct ConfirmDelete {
    studio: Studio,
}

impl ConfirmDelete {
    pub(super) fn new(studio: &Studio) -> Self {
        Self { studio: studio.clone() }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) -> Step {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("confirm_delete")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH - 2.0 * PADDING);
            ui.label(RichText::new(t!("studio.delete_title")).heading().strong());
            ui.label(t!("studio.delete_text", name = self.studio.name.as_str()));
            ui.add_space(ui.spacing().item_spacing.y);
            // The default answer is the harmless one, so it is the emphasised one.
            let cancel = Choice::new(t!("action.cancel"), Look::Emphasised);
            let delete = Choice::new(t!("action.delete"), Look::Destructive);
            let (cancel, delete) = button_row(ui, &cancel, &delete);
            if cancel.clicked() {
                step = Step::Close(None);
            }
            if delete.clicked() {
                step = Step::Close(Some(StoreCommand::Delete(self.studio.id)));
            }
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }
}
