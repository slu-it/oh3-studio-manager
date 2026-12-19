//! The add/edit sheet of an entry type: its name and its pattern, and what Save does with them.

use egui::{Checkbox, Context, Id, Modal, RichText, UiBuilder};
use oh3_core::{
    EntryType, EntryTypeId, MAX_TYPE_NAME_CHARS, NameError, StaffingRole, TypeFields, TypeName, TypePattern,
};
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use super::info_icon;
use super::name_field::{hint_line, name_field, reserved_line};
use super::sheet::{PADDING, WIDTH, WINDOW_GAP};
use oh3_ui::store::StoreCommand;
use oh3_ui::style::keep_focus_in_view;
use oh3_ui::widgets::pattern_swatches::pattern_swatches;

/// What the sheet edits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    /// A new entry type.
    New,
    /// This entry type's name and pattern.
    Edit(EntryType),
}

/// An open sheet: what it edits, the text typed so far and the pattern chosen.
#[derive(Debug)]
pub(super) struct TypeSheet {
    mode: Mode,
    text: String,
    /// The pattern the type's entries are drawn with: plain for a new type, the type's when editing; stored only on Save.
    pattern: TypePattern,
    /// The type's planning role: needing somebody free for a new type, the type's when editing; stored only on Save. The
    /// checkbox shows and sets only whether it binds (ADR 0023): a role it was not touched for is kept.
    staffing: StaffingRole,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Tells this opening's text field from every other's, so undo history does not carry over between sheets.
    opening: u64,
}

impl TypeSheet {
    pub(super) fn new(mode: Mode, opening: u64) -> Self {
        let (text, pattern, staffing) = match &mode {
            Mode::New => (String::new(), TypePattern::Plain, StaffingRole::NeedsFree),
            Mode::Edit(kind) => (kind.name.as_str().to_owned(), kind.pattern, kind.staffing),
        };
        Self {
            mode,
            text,
            pattern,
            staffing,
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
        let outcome = save_outcome(&self.mode, &self.text, self.pattern, self.staffing, types);
        let hint = match &outcome {
            SaveOutcome::Invalid(problem) => Some(problem.hint()),
            SaveOutcome::Unchanged | SaveOutcome::Send(_) => None,
        };
        hint_line(ui, hint.as_deref(), &t!("type.name_hint"));

        // Only the sheet's choice; it is stored with Save, and Cancel and Escape drop it.
        ui.label(t!("type.pattern"));
        if let Some(picked) = pattern_swatches(ui, Id::unique(("type_pattern", self.opening)), self.pattern) {
            self.pattern = picked;
        }
        let editing = match &self.mode {
            Mode::New => None,
            Mode::Edit(kind) => Some(kind.id),
        };
        let note_for = |pattern| {
            let shared = shared_with(pattern, editing, types);
            (!shared.is_empty()).then(|| t!("type.also_used_by", names = shared.join(", ")).into_owned())
        };
        let note = note_for(self.pattern);
        // The line is as tall as the tallest note any pattern would show, so the buttons do not move when the pattern
        // changes (a note may wrap to two lines in a narrow sheet).
        let mut reserves = vec![t!("type.also_used_by", names = "").into_owned()];
        reserves.extend(TypePattern::ALL.into_iter().filter_map(note_for));
        let reserves: Vec<&str> = reserves.iter().map(String::as_str).collect();
        reserved_line(ui, note.as_deref(), &reserves);

        self.needs_person_row(ui);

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

impl TypeSheet {
    /// The checkbox "needs a team member" with the info icon right of its text, ticked while the role binds; ticking or
    /// unticking it sets the role ([`role_of_the_box`]). The checkbox is the first widget of its scope, whose id comes
    /// from the opening as the other fields' do. Enter on it only toggles it (`enter_saves`).
    fn needs_person_row(&mut self, ui: &mut egui::Ui) {
        let scope = UiBuilder::new().scope_id(Id::unique(("type_needs_person", self.opening)));
        let mut binds = self.staffing == StaffingRole::Binds;
        let checkbox = ui
            .scope_builder(scope, |ui| ui.add(Checkbox::new(&mut binds, t!("type.needs_person"))))
            .inner;
        if checkbox.changed() {
            self.staffing = role_of_the_box(binds);
        }
        keep_focus_in_view(&checkbox);
        let (name, info) = (t!("type.needs_person_info_name"), t!("type.needs_person_info"));
        info_icon::show(
            ui,
            Id::unique(("type_needs_person_info", self.opening)),
            checkbox.rect,
            (&name, &info),
        );
    }
}

/// The role the checkbox "needs a team member" sets when it becomes `ticked`: binding, else needing somebody free.
fn role_of_the_box(ticked: bool) -> StaffingRole {
    if ticked {
        StaffingRole::Binds
    } else {
        StaffingRole::NeedsFree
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

/// The outcome of saving `text`, `pattern` and the planning role `staffing` in `mode`, with `types` the confirmed entry
/// types.
pub(crate) fn save_outcome(
    mode: &Mode,
    text: &str,
    pattern: TypePattern,
    staffing: StaffingRole,
    types: &[EntryType],
) -> SaveOutcome {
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
        Mode::New => SaveOutcome::Send(StoreCommand::AddType(TypeFields {
            name,
            pattern,
            staffing,
        })),
        Mode::Edit(kind) if kind.name == name && kind.pattern == pattern && kind.staffing == staffing => {
            SaveOutcome::Unchanged
        }
        Mode::Edit(kind) => SaveOutcome::Send(StoreCommand::UpdateType(
            kind.id,
            TypeFields {
                name,
                pattern,
                staffing,
            },
        )),
    }
}

/// The names of the other confirmed types (in list order) that `pattern` is also used by, ignoring the type being
/// edited; none for plain.
pub(crate) fn shared_with(pattern: TypePattern, editing: Option<EntryTypeId>, types: &[EntryType]) -> Vec<&str> {
    if pattern == TypePattern::Plain {
        return Vec::new();
    }
    types
        .iter()
        .filter(|kind| kind.pattern == pattern && Some(kind.id) != editing)
        .map(|kind| kind.name.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oh3_ui::test_support::{kind, type_fields, type_id};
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
            save_outcome(&Mode::New, text, TypePattern::Plain, StaffingRole::NeedsFree, &types()),
            SaveOutcome::Invalid(problem)
        );
    }

    #[test]
    fn exactly_the_longest_name_is_valid() {
        let text = "x".repeat(50);

        assert_eq!(
            save_outcome(&Mode::New, &text, TypePattern::Plain, StaffingRole::NeedsFree, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_fields(&text, TypePattern::Plain, false)))
        );
    }

    #[rstest]
    #[case::plain(TypePattern::Plain)]
    #[case::stripes(TypePattern::Stripes)]
    #[case::reverse_stripes(TypePattern::ReverseStripes)]
    #[case::dots(TypePattern::Dots)]
    #[case::wide_stripes(TypePattern::WideStripes)]
    fn a_new_type_is_added_with_the_trimmed_name_and_the_pattern(#[case] pattern: TypePattern) {
        assert_eq!(
            save_outcome(&Mode::New, "  Umbau ", pattern, StaffingRole::NeedsFree, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_fields("Umbau", pattern, false)))
        );
    }

    /// Shooting (2) with the planning role `staffing`.
    fn shooting(staffing: StaffingRole) -> EntryType {
        EntryType {
            staffing,
            ..kind(2, "Shooting", TypePattern::Stripes)
        }
    }

    /// What updating Shooting (2) to `text` with stripes and `staffing` sends.
    fn update(text: &str, staffing: StaffingRole) -> SaveOutcome {
        SaveOutcome::Send(StoreCommand::UpdateType(
            type_id(2),
            TypeFields {
                staffing,
                ..type_fields(text, TypePattern::Stripes, false)
            },
        ))
    }

    #[rstest]
    #[case::binding(StaffingRole::Binds)]
    #[case::needing_somebody_free(StaffingRole::NeedsFree)]
    #[case::marking(StaffingRole::Marker)]
    fn a_changed_name_updates_the_type_and_keeps_its_planning_role(#[case] staffing: StaffingRole) {
        assert_eq!(
            save_outcome(
                &Mode::Edit(shooting(staffing)),
                "Fotoshooting",
                TypePattern::Stripes,
                staffing,
                &types()
            ),
            update("Fotoshooting", staffing)
        );
    }

    #[rstest]
    #[case::ticked(StaffingRole::NeedsFree, StaffingRole::Binds)]
    #[case::unticked(StaffingRole::Binds, StaffingRole::NeedsFree)]
    #[case::a_marker_ticked(StaffingRole::Marker, StaffingRole::Binds)]
    fn a_changed_role_alone_updates_the_type(#[case] before: StaffingRole, #[case] after: StaffingRole) {
        assert_eq!(
            save_outcome(
                &Mode::Edit(shooting(before)),
                "Shooting",
                TypePattern::Stripes,
                after,
                &types()
            ),
            update("Shooting", after)
        );
    }

    #[rstest]
    #[case::binding(true)]
    #[case::needing_somebody_free(false)]
    fn a_new_type_is_added_with_the_role_of_the_sheets_checkbox(#[case] binds: bool) {
        let staffing = if binds {
            StaffingRole::Binds
        } else {
            StaffingRole::NeedsFree
        };

        assert_eq!(
            save_outcome(&Mode::New, "Umbau", TypePattern::Plain, staffing, &types()),
            SaveOutcome::Send(StoreCommand::AddType(type_fields("Umbau", TypePattern::Plain, binds)))
        );
    }

    #[test]
    fn a_changed_pattern_alone_updates_the_type() {
        assert_eq!(
            save_outcome(
                &Mode::Edit(kind(2, "Shooting", TypePattern::Stripes)),
                "Shooting",
                TypePattern::Plain,
                StaffingRole::NeedsFree,
                &types()
            ),
            SaveOutcome::Send(StoreCommand::UpdateType(
                type_id(2),
                type_fields("Shooting", TypePattern::Plain, false)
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
                StaffingRole::NeedsFree,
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
                StaffingRole::NeedsFree,
                &types()
            ),
            SaveOutcome::Send(StoreCommand::UpdateType(
                type_id(1),
                type_fields("ÄRGER", TypePattern::Plain, false)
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
                StaffingRole::NeedsFree,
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
                StaffingRole::NeedsFree,
                &types()
            ),
            SaveOutcome::Invalid(Problem::Empty)
        );
    }

    fn shared(pattern: TypePattern, editing: Option<u128>) -> Vec<String> {
        let types = vec![
            kind(1, "Ärger", TypePattern::Plain),
            kind(2, "Shooting", TypePattern::Stripes),
            kind(3, "Mietstudio", TypePattern::Dots),
            kind(4, "Event", TypePattern::Stripes),
            kind(5, "Umbau", TypePattern::Plain),
            kind(6, "Messe", TypePattern::Stripes),
        ];
        shared_with(pattern, editing.map(type_id), &types)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn plain_is_shared_with_nobody_even_when_other_types_are_plain() {
        assert_eq!(shared(TypePattern::Plain, None), Vec::<String>::new());
    }

    #[test]
    fn a_new_type_lists_every_type_with_the_pattern_in_list_order() {
        assert_eq!(shared(TypePattern::Stripes, None), ["Shooting", "Event", "Messe"]);
    }

    #[test]
    fn an_edited_type_is_left_out_of_its_own_note() {
        assert_eq!(shared(TypePattern::Stripes, Some(2)), ["Event", "Messe"]);
        assert_eq!(shared(TypePattern::Dots, Some(3)), Vec::<String>::new());
    }

    #[test]
    fn a_pattern_no_other_type_has_lists_nobody() {
        assert_eq!(shared(TypePattern::WideStripes, None), Vec::<String>::new());
    }
}
