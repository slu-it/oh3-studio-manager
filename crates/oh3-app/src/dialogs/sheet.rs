//! The add/edit sheet: what Save does with the typed text.

use egui::{Context, Id, Key, Modal, RichText, TextEdit, vec2};
use oh3_core::{Studio, StudioColor, StudioName};
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use crate::store::StoreCommand;
use crate::style::MIN_TOUCH;
use crate::widgets::swatches::swatches;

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
    /// This studio's name and colour.
    Edit(Studio),
}

/// An open sheet: what it edits, the text typed so far and the colour chosen.
#[derive(Debug)]
pub(super) struct Sheet {
    mode: Mode,
    text: String,
    /// The chosen colour: blue for a new studio, the studio's when editing; stored only on Save.
    color: StudioColor,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Tells this opening's text field from every other's, so undo history does not carry over between sheets.
    opening: u64,
}

impl Sheet {
    pub(super) fn new(mode: Mode, opening: u64) -> Self {
        let (text, color) = match &mode {
            Mode::New => (String::new(), StudioColor::default()),
            Mode::Edit(studio) => (studio.name.as_str().to_owned(), studio.color),
        };
        Self {
            mode,
            text,
            color,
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

        // Read before any widget runs: Enter in the field ends its focus within this frame.
        let field_id = Id::unique(("studio_name", self.opening));
        let focused = ui.memory(egui::Memory::focused);
        ui.label(RichText::new(title).heading().strong());
        let label = ui.label(t!("studio.name"));
        let field = ui.add(
            TextEdit::singleline(&mut self.text)
                .id(field_id)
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
        // Enter saves only when the field or nothing (e.g. after a click on the backdrop) had the focus at the start of
        // the frame. Enter on a focused swatch only picks it; on Cancel or Save it presses that button.
        let enter =
            !opening && focused.is_none_or(|id| id == field_id) && ui.input(|input| input.key_pressed(Key::Enter));
        let outcome = save_outcome(&self.mode, &self.text, self.color);
        let valid = outcome != SaveOutcome::Invalid;
        // The hint's line stays reserved while the name is valid, so the sheet does not change height (and the buttons do
        // not jump) when it goes away.
        let hint = egui::WidgetText::from(RichText::new(t!("studio.name_hint")).small().weak());
        if valid {
            let galley = hint.into_galley(ui, None, ui.available_width(), egui::TextStyle::Body);
            ui.allocate_space(vec2(0.0, galley.size().y));
        } else {
            ui.label(hint);
        }

        // Picking only changes the sheet's choice; it is stored with Save, and Cancel and Escape drop it.
        ui.label(t!("studio.color"));
        if let Some(color) = swatches(ui, Id::unique(("studio_color", self.opening)), self.color) {
            self.color = color;
        }

        ui.add_space(ui.spacing().item_spacing.y);
        let cancel = Choice::new(t!("action.cancel"), Look::Plain);
        let save = Choice::new(t!("action.save"), Look::Emphasised).enabled(valid);
        let (cancel, save) = button_row(ui, &cancel, &save);
        if cancel.clicked() {
            step = Step::Close(None);
        }
        let save_clicked = save.clicked();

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

/// The outcome of saving `text` with the chosen `color` in `mode`.
pub(crate) fn save_outcome(mode: &Mode, text: &str, color: StudioColor) -> SaveOutcome {
    let Ok(name) = StudioName::parse(text) else {
        return SaveOutcome::Invalid;
    };
    match mode {
        Mode::New => SaveOutcome::Send(StoreCommand::Add(name, color)),
        Mode::Edit(studio) if studio.name == name && studio.color == color => SaveOutcome::Unchanged,
        Mode::Edit(studio) => SaveOutcome::Send(StoreCommand::Update(studio.id, name, color)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{id, name};

    fn editing(text: &str) -> Mode {
        editing_in(text, StudioColor::Blue)
    }

    fn editing_in(text: &str, color: StudioColor) -> Mode {
        Mode::Edit(Studio {
            id: id(7),
            name: name(text),
            color,
        })
    }

    #[test]
    fn a_new_studio_is_added_with_the_trimmed_name_and_the_chosen_colour() {
        assert_eq!(
            save_outcome(&Mode::New, "  Studio C  ", StudioColor::Green),
            SaveOutcome::Send(StoreCommand::Add(name("Studio C"), StudioColor::Green))
        );
    }

    #[rstest::rstest]
    #[case::colour_kept(StudioColor::Red)]
    #[case::colour_changed_too(StudioColor::Purple)]
    fn a_changed_name_updates_the_studio_with_the_chosen_colour(#[case] chosen: StudioColor) {
        assert_eq!(
            save_outcome(&editing_in("Studio A", StudioColor::Red), "Studio B", chosen),
            SaveOutcome::Send(StoreCommand::Update(id(7), name("Studio B"), chosen))
        );
    }

    #[test]
    fn a_changed_colour_alone_updates_the_studio_with_the_same_name() {
        assert_eq!(
            save_outcome(
                &editing_in("Studio A", StudioColor::Red),
                " Studio A ",
                StudioColor::Teal
            ),
            SaveOutcome::Send(StoreCommand::Update(id(7), name("Studio A"), StudioColor::Teal))
        );
    }

    #[test]
    fn the_same_name_after_trimming_and_the_same_colour_close_without_a_command() {
        assert_eq!(
            save_outcome(&editing("Studio A"), "  Studio A ", StudioColor::Blue),
            SaveOutcome::Unchanged
        );
    }

    #[test]
    fn a_blank_name_is_invalid_when_adding_and_when_editing() {
        assert_eq!(save_outcome(&Mode::New, "   ", StudioColor::Blue), SaveOutcome::Invalid);
        assert_eq!(
            save_outcome(&editing("Studio A"), "", StudioColor::Red),
            SaveOutcome::Invalid
        );
    }
}
