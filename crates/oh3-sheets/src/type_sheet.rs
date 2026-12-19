//! The add/edit sheet of an entry type: its name and its pattern, and what Save does with them.

use egui::accesskit::Role;
use egui::{Context, Id, Modal, RadioButton, RichText, UiBuilder};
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
use oh3_ui::style::MIN_TOUCH;
use oh3_ui::style::keep_focus_in_view;
use oh3_ui::widgets::pattern_swatches::pattern_swatches;

/// Least height the fields' scroll area keeps in a short window.
const MIN_FIELDS_HEIGHT: f32 = 3.0 * MIN_TOUCH;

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
    /// The type's planning role: needing somebody free for a new type, the type's when editing; stored only on Save.
    staffing: StaffingRole,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// The height of the fields in the last frame; `None` before the first.
    fields_height: Option<f32>,
    /// The height of the buttons below the fields in the last frame; `None` before the first.
    footer_height: Option<f32>,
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
            fields_height: None,
            footer_height: None,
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
        let heading = ui.label(RichText::new(title).heading().strong());

        // The fields scroll when the window is short; the buttons stay in view (the area is sized as the other sheets'
        // are, `sheet_frame.rs`: the window less the title and the buttons as the last frame measured them).
        let room = ui.ctx().content_rect().height()
            - 2.0 * (WINDOW_GAP + PADDING)
            - heading.rect.height()
            - ui.spacing().item_spacing.y
            - self.footer_height.unwrap_or(0.0);
        // Both limits are set: the modal's free height grows a few points per frame while it centres itself, and
        // `auto_shrink` would follow it.
        let height = room
            .max(MIN_FIELDS_HEIGHT)
            .min(self.fields_height.unwrap_or(f32::INFINITY));
        let shown = egui::ScrollArea::vertical()
            .id_salt(("type_fields", self.opening))
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The area's limit is for its viewport: the content is as tall as it is.
                ui.set_max_height(f32::INFINITY);
                self.fields(ui, types)
            });
        let (enter, outcome) = shown.inner;
        if self.fields_height.is_none_or(|last| moved(last, shown.content_size.y)) {
            self.fields_height = Some(shown.content_size.y);
            ui.ctx().request_repaint();
        }

        ui.add_space(ui.spacing().item_spacing.y);
        let cancel = Choice::new(t!("action.cancel"), Look::Plain);
        let valid = !matches!(outcome, SaveOutcome::Invalid(_));
        let save = Choice::new(t!("action.save"), Look::Emphasised).enabled(valid);
        let (cancel, save) = button_row(ui, &cancel, &save);
        // The next frame leaves this much room below the fields.
        let footer = save.rect.bottom() - shown.inner_rect.bottom();
        if self.footer_height.is_none_or(|last| moved(last, footer)) {
            self.footer_height = Some(footer);
            ui.ctx().request_repaint();
        }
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
    /// The name field and hint, the pattern swatches and note, and the planning role rows; Enter in the name field is
    /// returned with what Save would do.
    fn fields(&mut self, ui: &mut egui::Ui, types: &[EntryType]) -> (bool, SaveOutcome) {
        let field_id = Id::unique(("type_name", self.opening));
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

        self.staffing_rows(ui);
        (enter, outcome)
    }

    /// The label "Personalplanung" with the three radio rows under it, one for each planning role, and the info icon
    /// right of the label (ADR 0023). The radios are one radio group named like the label. Each radio is the first
    /// widget of a scope whose id comes from the opening and the role, as the other fields' do, so the focus stays on
    /// the radio that was activated. The icon is made after the radios, so Tab reaches it after them. Enter on a radio
    /// only selects it (`enter_saves`).
    fn staffing_rows(&mut self, ui: &mut egui::Ui) {
        // The label's row is as tall as a touch target, so the icon right of it is one.
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let label = ui
            .allocate_ui_with_layout(egui::vec2(ui.available_width(), MIN_TOUCH), row, |ui| {
                ui.label(t!("type.staffing"))
            })
            .response
            .rect;
        let group = UiBuilder::new()
            .accessibility_role(Role::RadioGroup)
            .accessibility_label(t!("type.staffing"));
        ui.scope_builder(group, |ui| self.radios(ui));
        Self::staffing_info(ui, self.opening, label);
    }

    /// The three radios, in the order of the roles' list.
    fn radios(&mut self, ui: &mut egui::Ui) {
        for (role, text) in staffing_choices() {
            let scope = UiBuilder::new().scope_id(Id::unique(("type_staffing", role.key(), self.opening)));
            let radio = ui
                .scope_builder(scope, |ui| ui.add(RadioButton::new(self.staffing == role, text)))
                .inner;
            if radio.clicked() {
                self.staffing = role;
            }
            keep_focus_in_view(&radio);
        }
    }

    /// The info icon right of the staffing `label`, with the text about the three roles.
    fn staffing_info(ui: &mut egui::Ui, opening: u64, label: egui::Rect) {
        let (name, info) = (t!("type.staffing_info_name"), t!("type.staffing_info"));
        info_icon::show(ui, Id::unique(("type_staffing_info", opening)), label, (&name, &info));
    }
}

/// The planning roles with their radios' texts, top to bottom.
fn staffing_choices() -> [(StaffingRole, std::borrow::Cow<'static, str>); 3] {
    [
        (StaffingRole::Binds, t!("type.staffing_binds")),
        (StaffingRole::NeedsFree, t!("type.staffing_free")),
        (StaffingRole::Marker, t!("type.staffing_marker")),
    ]
}

/// Whether a height measured in two frames differs by more than the half point that laid-out text varies by.
pub(super) fn moved(last: f32, now: f32) -> bool {
    (last - now).abs() > 0.5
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
