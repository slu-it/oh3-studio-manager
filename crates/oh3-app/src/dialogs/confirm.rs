//! The delete confirmation: names what is lost, and Cancel is the default (`docs/safety.md`).

use egui::{Align, Button, Id, Layout, Modal, RichText, vec2};
use oh3_core::Studio;
use rust_i18n::t;

use super::Step;
use crate::store::StoreCommand;
use crate::style::MIN_TOUCH;

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Width of each of the two buttons. A label wider than this (not the case for the German and English ones) would make
/// the pair stick out to the right; sizing the space from the real widths would need a measuring pass.
const BUTTON_WIDTH: f32 = 128.0;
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
            // Left to right, so Cancel comes first in the Tab order (Tab then Enter must not delete); both buttons have
            // the same fixed width, which lets a leading space push them to the right edge.
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(ui.available_width() - 2.0 * BUTTON_WIDTH - ui.spacing().item_spacing.x);
                let size = vec2(BUTTON_WIDTH, MIN_TOUCH);
                // The default answer is the harmless one, so it is the emphasised one.
                let fill = ui.visuals().selection.bg_fill;
                let cancel = Button::new(RichText::new(t!("action.cancel")).strong())
                    .fill(fill)
                    .min_size(size);
                if ui.add(cancel).clicked() {
                    step = Step::Close(None);
                }
                let error = crate::style::destructive(ui.visuals());
                let delete = Button::new(RichText::new(t!("action.delete")).color(error)).min_size(size);
                if ui.add(delete).clicked() {
                    step = Step::Close(Some(StoreCommand::Delete(self.studio.id)));
                }
            });
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }
}
