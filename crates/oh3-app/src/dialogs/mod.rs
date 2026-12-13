//! The modal sheet that adds a studio or edits its name and colour, and the dialog that confirms deleting one
//! (ADR 0009).

mod buttons;
mod confirm;
#[cfg(test)]
mod confirm_tests;
mod sheet;
#[cfg(test)]
mod sheet_color_tests;
#[cfg(test)]
mod tests;

use oh3_core::Studio;

use crate::store::StoreCommand;

/// What the user did with a modal this frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Still open.
    Open,
    /// Closed, with the command to send if there is one.
    Close(Option<StoreCommand>),
}

/// Which modals are open. At most one of each; the window draws them above everything else.
#[derive(Debug, Default)]
pub(crate) struct Dialogs {
    sheet: Option<sheet::Sheet>,
    confirm: Option<confirm::ConfirmDelete>,
    /// How many sheets were opened so far.
    openings: u64,
}

impl Dialogs {
    /// Opens the sheet for a new studio.
    pub(crate) fn open_new(&mut self) {
        self.open(sheet::Mode::New);
    }

    /// Opens the sheet for renaming `studio`.
    pub(crate) fn open_edit(&mut self, studio: &Studio) {
        self.open(sheet::Mode::Edit(studio.clone()));
    }

    fn open(&mut self, mode: sheet::Mode) {
        self.openings += 1;
        self.sheet = Some(sheet::Sheet::new(mode, self.openings));
    }

    /// Asks whether to delete `studio`; the dialog names it as it is now.
    pub(crate) fn ask_delete(&mut self, studio: &Studio) {
        self.confirm = Some(confirm::ConfirmDelete::new(studio));
    }

    /// Draws whatever is open and hands the commands the user confirmed to `send`.
    pub(crate) fn show(&mut self, ctx: &egui::Context, mut send: impl FnMut(StoreCommand)) {
        if let Some(sheet) = &mut self.sheet
            && let Step::Close(command) = sheet.show(ctx)
        {
            self.sheet = None;
            if let Some(command) = command {
                send(command);
            }
        }
        if let Some(confirm) = &mut self.confirm
            && let Step::Close(command) = confirm.show(ctx)
        {
            self.confirm = None;
            if let Some(command) = command {
                send(command);
            }
        }
    }
}

/// Whether the user pressed Escape for this modal, which is the only way a modal closes besides its buttons: a click
/// on the backdrop (`ModalResponse::backdrop_response`) is ignored, so text typed is not lost by a stray click.
///
/// Measured in a kittest: a focused single-line `TextEdit` does not consume Escape (so the modal sees it), and Enter in it
/// ends its focus (`lost_focus`) with the key still readable as pressed, so the same frame can act on both.
fn escape_pressed<T>(ctx: &egui::Context, modal: &egui::ModalResponse<T>) -> bool {
    modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}
