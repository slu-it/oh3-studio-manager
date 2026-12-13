//! The add/edit sheet: what Save does with the typed text.

use egui::{Align, Button, Context, Id, Key, Layout, Modal, RichText, TextEdit, UiBuilder, vec2};
use oh3_core::{Studio, StudioName};
use rust_i18n::t;

use super::Step;
use crate::store::StoreCommand;
use crate::style::MIN_TOUCH;

/// The sheet's width on a wide window, in points.
const WIDTH: f32 = 480.0;
/// Space between the sheet's edge and its content.
const PADDING: f32 = 20.0;
/// Space between the sheet and the window's edge at the narrowest.
const WINDOW_GAP: f32 = 16.0;

/// What the sheet edits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    /// A new studio.
    New,
    /// This studio's name.
    Edit(Studio),
}

/// An open sheet: what it edits and the text typed so far.
#[derive(Debug)]
pub(super) struct Sheet {
    mode: Mode,
    text: String,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Tells this opening's text field from every other's, so undo history does not carry over between sheets.
    opening: u64,
}

impl Sheet {
    pub(super) fn new(mode: Mode, opening: u64) -> Self {
        let text = match &mode {
            Mode::New => String::new(),
            Mode::Edit(studio) => studio.name.as_str().to_owned(),
        };
        Self {
            mode,
            text,
            focus_pending: true,
            opening,
        }
    }
}

impl Sheet {
    /// Draws the sheet as a modal over everything and reports whether the user closed it.
    pub(super) fn show(&mut self, ctx: &Context) -> Step {
        let width = WIDTH.min(ctx.content_rect().width() - 2.0 * WINDOW_GAP);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("studio_sheet")).frame(frame).show(ctx, |ui| {
            ui.set_width(width - 2.0 * PADDING);
            step = self.content(ui);
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }

    fn content(&mut self, ui: &mut egui::Ui) -> Step {
        let title = match self.mode {
            Mode::New => t!("studio.new_title"),
            Mode::Edit(_) => t!("studio.edit_title"),
        };
        let mut step = Step::Open;

        // The header's room is reserved first, but its buttons are drawn after the field: what they enable and what
        // Enter does must follow the text as this frame's events left it.
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), MIN_TOUCH), egui::Sense::hover());
        // Centred but not stretched, so the title's own rect is as wide as its text and clears the buttons.
        let text = egui::WidgetText::from(RichText::new(title).heading().strong());
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            header.width(),
            egui::TextStyle::Heading,
        );
        let rect = egui::Align2::CENTER_CENTER.align_size_within_rect(galley.size(), header);
        ui.put(rect, egui::Label::new(egui::WidgetText::Galley(galley)));

        let label = ui.label(t!("studio.name"));
        let field = ui.add(
            TextEdit::singleline(&mut self.text)
                .id(Id::unique(("studio_name", self.opening)))
                .char_limit(oh3_core::MAX_NAME_CHARS)
                .desired_width(f32::INFINITY)
                .min_size(vec2(0.0, MIN_TOUCH))
                .margin(egui::Margin::symmetric(12, 8)),
        );
        let field = field.labelled_by(label.id);
        // The frame the sheet opens in still holds the Enter that pressed the button opening it: it must not save.
        let opening = std::mem::take(&mut self.focus_pending);
        if opening {
            field.request_focus();
        }
        // Enter saves whatever has focus (the field, which it unfocuses, or nothing, e.g. after a click on the backdrop).
        // With a button focused the button's own click comes first below and closes the sheet its way.
        let enter = !opening && ui.input(|input| input.key_pressed(Key::Enter));
        let outcome = save_outcome(&self.mode, &self.text);
        let valid = outcome != SaveOutcome::Invalid;
        if !valid {
            ui.label(RichText::new(t!("studio.name_hint")).small().weak());
        }

        let mut side = |layout: Layout, add: &mut dyn FnMut(&mut egui::Ui)| {
            let mut child = ui.new_child(UiBuilder::new().max_rect(header).layout(layout));
            add(&mut child);
        };
        side(Layout::left_to_right(Align::Center), &mut |ui| {
            if ui.add(Button::new(t!("action.cancel"))).clicked() {
                step = Step::Close(None);
            }
        });
        let mut save_clicked = false;
        side(Layout::right_to_left(Align::Center), &mut |ui| {
            let fill = ui.visuals().selection.bg_fill;
            let save = Button::new(RichText::new(t!("action.save")).strong()).fill(fill);
            save_clicked = ui.add_enabled(valid, save).clicked();
        });

        if (save_clicked || enter) && step == Step::Open {
            // Save is disabled while the name is invalid, so only Enter can get here with `Invalid`: it does nothing.
            step = match outcome {
                SaveOutcome::Invalid => Step::Open,
                SaveOutcome::Unchanged => Step::Close(None),
                SaveOutcome::Send(command) => Step::Close(Some(command)),
            };
        }
        step
    }
}

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SaveOutcome {
    /// The text is no valid name; Save is disabled.
    Invalid,
    /// Editing, and the name stayed as it was: close without a command.
    Unchanged,
    /// Close and send this command.
    Send(StoreCommand),
}

/// The outcome of saving `text` in `mode`.
pub(crate) fn save_outcome(mode: &Mode, text: &str) -> SaveOutcome {
    let Ok(name) = StudioName::parse(text) else {
        return SaveOutcome::Invalid;
    };
    match mode {
        Mode::New => SaveOutcome::Send(StoreCommand::Add(name)),
        Mode::Edit(studio) if studio.name == name => SaveOutcome::Unchanged,
        Mode::Edit(studio) => SaveOutcome::Send(StoreCommand::Rename(studio.id, name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oh3_core::StudioId;

    fn name(text: &str) -> StudioName {
        StudioName::parse(text).unwrap()
    }

    fn editing(text: &str) -> Mode {
        Mode::Edit(Studio {
            id: StudioId(7),
            name: name(text),
        })
    }

    #[test]
    fn a_new_studio_is_added_with_the_trimmed_name() {
        assert_eq!(
            save_outcome(&Mode::New, "  Studio C  "),
            SaveOutcome::Send(StoreCommand::Add(name("Studio C")))
        );
    }

    #[test]
    fn a_changed_name_renames_the_studio() {
        assert_eq!(
            save_outcome(&editing("Studio A"), "Studio B"),
            SaveOutcome::Send(StoreCommand::Rename(StudioId(7), name("Studio B")))
        );
    }

    #[test]
    fn the_same_name_after_trimming_closes_without_a_command() {
        assert_eq!(
            save_outcome(&editing("Studio A"), "  Studio A "),
            SaveOutcome::Unchanged
        );
    }

    #[test]
    fn a_blank_name_is_invalid_when_adding_and_when_editing() {
        assert_eq!(save_outcome(&Mode::New, "   "), SaveOutcome::Invalid);
        assert_eq!(save_outcome(&editing("Studio A"), ""), SaveOutcome::Invalid);
    }
}
