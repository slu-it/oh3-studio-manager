//! The add/edit sheet of an entry type: its name and the "striped" choice (its pattern), and what Save does with them.

use egui::{Context, Id, Modal, RichText};
use oh3_core::{EntryType, MAX_TYPE_NAME_CHARS, NameError, TypeName, TypePattern};
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use super::name_field::{hint_line, name_field};
use super::sheet::{PADDING, WIDTH, WINDOW_GAP};
use crate::store::StoreCommand;

/// What the sheet edits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    /// A new entry type.
    New,
    /// This entry type's name and pattern.
    Edit(EntryType),
}

/// An open sheet: what it edits, the text typed so far and the checkbox.
#[derive(Debug)]
pub(super) struct TypeSheet {
    mode: Mode,
    text: String,
    /// The pattern the type's entries are drawn with: plain for a new type, the type's when editing; stored only on Save.
    pattern: TypePattern,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Tells this opening's text field from every other's, so undo history does not carry over between sheets.
    opening: u64,
}

impl TypeSheet {
    pub(super) fn new(mode: Mode, opening: u64) -> Self {
        let (text, pattern) = match &mode {
            Mode::New => (String::new(), TypePattern::Plain),
            Mode::Edit(kind) => (kind.name.as_str().to_owned(), kind.pattern),
        };
        Self {
            mode,
            text,
            pattern,
            focus_pending: true,
            opening,
        }
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `types` are the confirmed
    /// entry types, for the check that no other has the same name.
    pub(super) fn show(&mut self, ctx: &Context, types: &[EntryType]) -> Step {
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

    fn content(&mut self, ui: &mut egui::Ui, types: &[EntryType]) -> Step {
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
        let outcome = save_outcome(&self.mode, &self.text, self.pattern, types);
        let hint = match &outcome {
            SaveOutcome::Invalid(problem) => Some(problem.hint()),
            SaveOutcome::Unchanged | SaveOutcome::Send(_) => None,
        };
        hint_line(ui, hint.as_deref(), &t!("type.name_hint"));

        // Only the sheet's choice; it is stored with Save, and Cancel and Escape drop it. Until the pattern picker
        // (ADR 0015) the box shows every pattern but plain as ticked, and only a click changes the pattern: ticking
        // gives stripes, unticking plain, so an untouched edit keeps the type's pattern.
        let mut striped = self.pattern != TypePattern::Plain;
        if ui.checkbox(&mut striped, t!("type.striped_option")).changed() {
            self.pattern = if striped {
                TypePattern::Stripes
            } else {
                TypePattern::Plain
            };
        }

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

/// The outcome of saving `text` and `pattern` in `mode`, with `types` the confirmed entry types.
pub(crate) fn save_outcome(mode: &Mode, text: &str, pattern: TypePattern, types: &[EntryType]) -> SaveOutcome {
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
        Mode::New => SaveOutcome::Send(StoreCommand::AddType(name, pattern)),
        Mode::Edit(kind) if kind.name == name && kind.pattern == pattern => SaveOutcome::Unchanged,
        Mode::Edit(kind) => SaveOutcome::Send(StoreCommand::UpdateType(kind.id, name, pattern)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{kind, type_id, type_name};
    use rstest::rstest;

    fn types() -> Vec<EntryType> {
        vec![
            kind(1, "Ärger", TypePattern::Plain),
            kind(2, "Shooting", TypePattern::Stripes),
        ]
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
            save_outcome(&Mode::New, text, TypePattern::Plain, &types()),
            SaveOutcome::Invalid(problem)
        );
    }

    #[test]
    fn exactly_the_longest_name_is_valid() {
        let text = "x".repeat(50);

        assert_eq!(
            save_outcome(&Mode::New, &text, TypePattern::Plain, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_name(&text), TypePattern::Plain))
        );
    }

    #[rstest]
    #[case::plain(TypePattern::Plain)]
    #[case::stripes(TypePattern::Stripes)]
    #[case::dots(TypePattern::Dots)]
    fn a_new_type_is_added_with_the_trimmed_name_and_the_pattern(#[case] pattern: TypePattern) {
        assert_eq!(
            save_outcome(&Mode::New, "  Umbau ", pattern, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_name("Umbau"), pattern))
        );
    }

    #[test]
    fn a_changed_name_updates_the_type() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(2, "Shooting", TypePattern::Stripes)),
                "Fotoshooting",
                TypePattern::Stripes,
                &types()
            ),
            SaveOutcome::Send(StoreCommand::UpdateType(
                type_id(2),
                type_name("Fotoshooting"),
                TypePattern::Stripes
            ))
        );
    }

    #[test]
    fn a_changed_pattern_alone_updates_the_type() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(2, "Shooting", TypePattern::Stripes)),
                "Shooting",
                TypePattern::Plain,
                &types()
            ),
            SaveOutcome::Send(StoreCommand::UpdateType(
                type_id(2),
                type_name("Shooting"),
                TypePattern::Plain
            ))
        );
    }

    #[rstest]
    #[case::stripes(TypePattern::Stripes)]
    #[case::dots(TypePattern::Dots)]
    fn nothing_changed_closes_without_a_command(#[case] pattern: TypePattern) {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(2, "Shooting", pattern)),
                " Shooting ",
                pattern,
                &types()
            ),
            SaveOutcome::Unchanged
        );
    }

    #[test]
    fn a_type_may_change_its_own_name_to_another_case() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
                "ÄRGER",
                TypePattern::Plain,
                &types()
            ),
            SaveOutcome::Send(StoreCommand::UpdateType(
                type_id(1),
                type_name("ÄRGER"),
                TypePattern::Plain
            ))
        );
    }

    #[test]
    fn an_edited_type_cannot_take_another_types_name() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
                "shooting",
                TypePattern::Plain,
                &types()
            ),
            SaveOutcome::Invalid(Problem::Taken)
        );
    }

    #[test]
    fn an_edited_type_with_an_emptied_name_is_invalid() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(1, "Ärger", TypePattern::Plain)),
                "",
                TypePattern::Plain,
                &types()
            ),
            SaveOutcome::Invalid(Problem::Empty)
        );
    }
}
