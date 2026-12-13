//! The add/edit sheet of a booking type: its name and the "striped" choice, and what Save does with them.

use egui::{Context, Id, Modal, RichText};
use oh3_core::{BookingType, MAX_TYPE_NAME_CHARS, NameError, TypeName};
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use super::name_field::{hint_line, name_field};
use crate::store::StoreCommand;

/// The sheet's width on a wide window, in points.
const WIDTH: f32 = 480.0;
/// Space between the sheet's edge and its content.
const PADDING: f32 = 20.0;
/// Space between the sheet and the window's edge at the narrowest.
const WINDOW_GAP: f32 = 16.0;

/// What the sheet edits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    /// A new booking type.
    New,
    /// This booking type's name and striping.
    Edit(BookingType),
}

/// An open sheet: what it edits, the text typed so far and the checkbox.
#[derive(Debug)]
pub(super) struct TypeSheet {
    mode: Mode,
    text: String,
    /// Whether the type's bookings are drawn striped: off for a new type, the type's when editing; stored only on Save.
    striped: bool,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Tells this opening's text field from every other's, so undo history does not carry over between sheets.
    opening: u64,
}

impl TypeSheet {
    pub(super) fn new(mode: Mode, opening: u64) -> Self {
        let (text, striped) = match &mode {
            Mode::New => (String::new(), false),
            Mode::Edit(kind) => (kind.name.as_str().to_owned(), kind.striped),
        };
        Self {
            mode,
            text,
            striped,
            focus_pending: true,
            opening,
        }
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `types` are the confirmed
    /// booking types, for the check that no other has the same name.
    pub(super) fn show(&mut self, ctx: &Context, types: &[BookingType]) -> Step {
        let width = WIDTH.min(ctx.content_rect().width() - 2.0 * WINDOW_GAP);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("type_sheet")).frame(frame).show(ctx, |ui| {
            ui.set_width(width - 2.0 * PADDING);
            step = self.content(ui, types);
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }

    fn content(&mut self, ui: &mut egui::Ui, types: &[BookingType]) -> Step {
        let title = match self.mode {
            Mode::New => t!("type.new_title"),
            Mode::Edit(_) => t!("type.edit_title"),
        };
        let mut step = Step::Open;

        let field_id = Id::unique(("type_name", self.opening));
        ui.label(RichText::new(title).heading().strong());
        let enter = name_field(
            ui,
            field_id,
            &t!("type.name"),
            &mut self.text,
            None,
            &mut self.focus_pending,
        );
        let outcome = save_outcome(&self.mode, &self.text, self.striped, types);
        let hint = match &outcome {
            SaveOutcome::Invalid(problem) => Some(problem.hint()),
            SaveOutcome::Unchanged | SaveOutcome::Send(_) => None,
        };
        hint_line(ui, hint.as_deref(), &t!("type.name_hint"));

        // Only the sheet's choice; it is stored with Save, and Cancel and Escape drop it.
        ui.checkbox(&mut self.striped, t!("type.striped_option"));

        ui.add_space(ui.spacing().item_spacing.y);
        let cancel = Choice::new(t!("action.cancel"), Look::Plain);
        let valid = !matches!(outcome, SaveOutcome::Invalid(_));
        let save = Choice::new(t!("action.save"), Look::Emphasised).enabled(valid);
        let (cancel, save) = button_row(ui, &cancel, &save);
        if cancel.clicked() {
            step = Step::Close(None);
        }
        let save_clicked = save.clicked();

        if (save_clicked || enter) && step == Step::Open {
            // Save is disabled while the name is invalid, so only Enter can get here with `Invalid`: it does nothing.
            step = match outcome {
                SaveOutcome::Invalid(_) => Step::Open,
                SaveOutcome::Unchanged => Step::Close(None),
                SaveOutcome::Send(command) => Step::Close(Some(command)),
            };
        }
        step
    }
}

/// Why a name cannot be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    Empty,
    TooLong,
    /// Another confirmed type has the same name, ignoring case.
    Taken,
}

impl Problem {
    /// The hint shown under the field.
    fn hint(self) -> String {
        match self {
            Self::Empty => t!("type.name_hint"),
            Self::TooLong => t!("type.name_too_long", max = MAX_TYPE_NAME_CHARS),
            Self::Taken => t!("type.name_taken"),
        }
        .into_owned()
    }
}

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SaveOutcome {
    /// The text is no valid name; Save is disabled.
    Invalid(Problem),
    /// Editing, and nothing changed: close without a command.
    Unchanged,
    /// Close and send this command.
    Send(StoreCommand),
}

/// The outcome of saving `text` and `striped` in `mode`, with `types` the confirmed booking types.
pub(crate) fn save_outcome(mode: &Mode, text: &str, striped: bool, types: &[BookingType]) -> SaveOutcome {
    let name = match TypeName::parse(text) {
        Ok(name) => name,
        Err(NameError::Empty) => return SaveOutcome::Invalid(Problem::Empty),
        Err(NameError::TooLong { .. }) => return SaveOutcome::Invalid(Problem::TooLong),
    };
    // A type may take its own name again (in another case); only another type's name is taken.
    let own = match mode {
        Mode::New => None,
        Mode::Edit(kind) => Some(kind.id),
    };
    if types
        .iter()
        .any(|kind| Some(kind.id) != own && kind.name.same_as(&name))
    {
        return SaveOutcome::Invalid(Problem::Taken);
    }
    match mode {
        Mode::New => SaveOutcome::Send(StoreCommand::AddType(name, striped)),
        Mode::Edit(kind) if kind.name == name && kind.striped == striped => SaveOutcome::Unchanged,
        Mode::Edit(kind) => SaveOutcome::Send(StoreCommand::UpdateType(kind.id, name, striped)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{kind, type_id, type_name};
    use rstest::rstest;

    fn types() -> Vec<BookingType> {
        vec![kind(1, "Ärger", false), kind(2, "Shooting", true)]
    }

    #[rstest]
    #[case::empty("", Problem::Empty)]
    #[case::blank("   ", Problem::Empty)]
    #[case::too_long(&"x".repeat(51), Problem::TooLong)]
    #[case::same_name("Shooting", Problem::Taken)]
    #[case::same_name_in_another_case("ÄRGER", Problem::Taken)]
    #[case::same_name_trimmed("  ärger ", Problem::Taken)]
    fn a_new_name_that_is_empty_too_long_or_taken_is_invalid(#[case] text: &str, #[case] problem: Problem) {
        assert_eq!(
            save_outcome(&Mode::New, text, false, &types()),
            SaveOutcome::Invalid(problem)
        );
    }

    #[test]
    fn exactly_the_longest_name_is_valid() {
        let text = "x".repeat(50);

        assert_eq!(
            save_outcome(&Mode::New, &text, false, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_name(&text), false))
        );
    }

    #[rstest]
    #[case::plain(false)]
    #[case::striped(true)]
    fn a_new_type_is_added_with_the_trimmed_name_and_the_checkbox(#[case] striped: bool) {
        assert_eq!(
            save_outcome(&Mode::New, "  Umbau ", striped, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_name("Umbau"), striped))
        );
    }

    #[test]
    fn a_changed_name_updates_the_type() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(2, "Shooting", true)), "Fotoshooting", true, &types()),
            SaveOutcome::Send(StoreCommand::UpdateType(type_id(2), type_name("Fotoshooting"), true))
        );
    }

    #[test]
    fn a_changed_checkbox_alone_updates_the_type() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(2, "Shooting", true)), "Shooting", false, &types()),
            SaveOutcome::Send(StoreCommand::UpdateType(type_id(2), type_name("Shooting"), false))
        );
    }

    #[test]
    fn nothing_changed_closes_without_a_command() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(2, "Shooting", true)), " Shooting ", true, &types()),
            SaveOutcome::Unchanged
        );
    }

    #[test]
    fn a_type_may_change_its_own_name_to_another_case() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(1, "Ärger", false)), "ÄRGER", false, &types()),
            SaveOutcome::Send(StoreCommand::UpdateType(type_id(1), type_name("ÄRGER"), false))
        );
    }

    #[test]
    fn an_edited_type_cannot_take_another_types_name() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(1, "Ärger", false)), "shooting", false, &types()),
            SaveOutcome::Invalid(Problem::Taken)
        );
    }

    #[test]
    fn an_edited_type_with_an_emptied_name_is_invalid() {
        assert_eq!(
            save_outcome(&Mode::Edit(kind(1, "Ärger", false)), "", false, &types()),
            SaveOutcome::Invalid(Problem::Empty)
        );
    }
}
