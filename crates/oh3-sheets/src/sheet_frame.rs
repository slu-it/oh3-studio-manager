//! The frame of a sheet whose fields scroll (an entry, a customer, a booking): the modal with its title, the fields' scroll
//! area, the warnings and the save's status below it and the row of buttons; the wait for the worker's answer, and when Enter
//! and Escape act. A sheet gives it its parts ([`Contents`]) and does what its [`Answer`] says.

use egui::{Context, Id, Key, LayerId, Modal, Response, RichText, Ui};
use rust_i18n::t;

use super::Known;
use super::buttons::{Choice, Look, button_row_with};
use super::enter::{enter_pressed, enter_saves};
use super::fields::{WARNING_LINES, warning_box};
use super::saving::SaveState;
use super::sheet::{PADDING, WIDTH, WINDOW_GAP};
use oh3_ui::widgets::keys::{self, drop_presses};

/// Least height the fields' scroll area keeps in a short window: enough for the four rows of a focused note (94 points)
/// and, with the space around it, three touch targets between the heading and the buttons. Not more than 102: with three
/// warning boxes the sheet then still keeps its gap to the smallest window (800 × 500), within a point.
const MIN_FIELDS_HEIGHT: f32 = 102.0;

/// The lines each warning box shows while there is more than one: the rest is counted, so that the boxes, the fields
/// and the buttons fit the smallest window (800 × 500).
const WARNINGS_TOGETHER_LINES: usize = 1;

/// A line of the warning box: what is drawn, and what a screen reader says for it (they differ where the line has icons).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WarningLine {
    pub(super) shown: String,
    pub(super) spoken: String,
}

impl WarningLine {
    /// A line a screen reader says as it is drawn.
    pub(super) fn plain(text: String) -> Self {
        Self {
            spoken: text.clone(),
            shown: text,
        }
    }
}

/// The warning box above the buttons: its title and a line for each thing it warns of.
#[derive(Debug)]
pub(super) struct Warning {
    pub(super) title: String,
    pub(super) lines: Vec<WarningLine>,
}

/// What a sheet puts into its frame.
pub(super) trait Contents {
    /// Tells the sheet's modal, scroll area and buttons from those of the other sheets.
    const NAME: &'static str;

    fn title(&self) -> String;

    /// The warnings above the buttons, in the order they are drawn, top first. Asked before the fields run, so they are
    /// about the draft as the last frame left them.
    fn warnings(&self, known: &Known<'_>) -> Vec<Warning>;

    /// Draws the fields, with ids of their own for each `opening`. `focus` is for the field the sheet opens with: (take
    /// the keyboard focus, scroll into view).
    fn fields(&mut self, ui: &mut Ui, known: &Known<'_>, opening: u64, focus: (bool, bool));

    /// The ids of the single-line text fields, where Enter saves.
    fn enter_fields(&self, opening: u64) -> Vec<Id>;

    /// Whether Save is enabled. Asked after the fields ran, so it counts what was typed in this frame.
    fn valid(&self, known: &Known<'_>) -> bool;

    /// Whether the sheet edits a stored record, so that it has a Delete button.
    fn editing(&self) -> bool;

    /// "The … could not be saved."
    fn save_failed(&self) -> String;
}

/// What the user did with the sheet this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// Nothing that leaves the sheet.
    Open,
    /// Cancel or Escape: the sheet closes.
    Cancel,
    Delete,
    /// Save or Enter. Enter gets here with an invalid draft too: the sheet then shows every error.
    Save,
}

/// The state of an open sheet's frame.
#[derive(Debug)]
pub(super) struct SheetFrame {
    /// Tells this opening's fields from every other's, so that undo history does not carry over between sheets.
    opening: u64,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Set until a frame started with the footer's height measured: the field with the focus is scrolled into view in
    /// each frame up to that one, because the area shrinks once the footer is known. With the focused field first in every
    /// sheet (2026-12-18) this moves nothing; kept for a sheet that opens on a field further down.
    reveal_pending: bool,
    /// The height of the fields in the last frame; `None` before the first.
    fields_height: Option<f32>,
    /// The height of the warning and the buttons below the fields in the last frame; `None` before the first.
    footer_height: Option<f32>,
    /// The save the sheet waits for, its failure and the focus around them.
    pub(super) saving: SaveState,
    above: Above,
}

impl SheetFrame {
    pub(super) fn new(opening: u64) -> Self {
        Self {
            opening,
            focus_pending: true,
            reveal_pending: true,
            fields_height: None,
            footer_height: None,
            saving: SaveState::default(),
            above: Above::default(),
        }
    }

    /// The sheet asks for another one above it with its control `opener`, which gets the focus back when that closes.
    pub(super) fn opens_another(&mut self, opener: Option<Id>) {
        self.above.opener = opener;
    }

    /// Draws the sheet as a modal over everything and reports what the user did. `blocked`: another sheet or dialog is
    /// open above it, so no key is for this one.
    pub(super) fn show<C: Contents>(
        &mut self,
        ctx: &Context,
        known: &Known<'_>,
        blocked: bool,
        contents: &mut C,
    ) -> Answer {
        let width = WIDTH.min(ctx.content_rect().width() - 2.0 * WINDOW_GAP);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let modal = Modal::new(Id::unique((C::NAME, "sheet"))).frame(frame);
        let uncovering = self.above.follow(ctx, modal.area.layer(), blocked);
        // Enter and Escape are not for the sheet in the frame that first shows a failure (they were meant for the wait)
        // and in those after the layer above closed (they were meant for that).
        let quiet = self.saving.take_fresh() || uncovering;
        let mut answer = Answer::Open;
        let response = modal.show(ctx, |ui| {
            ui.set_width(width - 2.0 * PADDING);
            answer = self.content(ui, known, (blocked, quiet), contents);
        });
        self.above.drawn(ctx);
        // Nor is Escape while the save waits (the sheet cannot be left with the answer still to come), while another layer
        // is above or in the frame that asks for one.
        let mine = !blocked && !quiet && !self.saving.locked() && matches!(answer, Answer::Open | Answer::Save);
        if mine && super::escape_pressed(ctx, &response) {
            answer = Answer::Cancel;
        }
        answer
    }

    /// `blocked`: a sheet or dialog is open above this one; `quiet`: Enter in this frame was not meant for the sheet.
    fn content<C: Contents>(
        &mut self,
        ui: &mut Ui,
        known: &Known<'_>,
        (blocked, quiet): (bool, bool),
        contents: &mut C,
    ) -> Answer {
        let now = ui.input(|input| input.time);
        // The lock shows only when the answer is slow: a save that takes milliseconds must not flash the sheet dim.
        if self.saving.locked() && !self.saving.slow(now) {
            ui.visuals_mut().disabled_alpha = 1.0;
        }
        // Not while covered: the request would take the focus from the layer above and be lost here.
        if !self.above.covered
            && let Some(id) = self.saving.take_refocus()
        {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        // Read before any widget runs: Enter in a field ends its focus within this frame.
        let focused = ui.memory(egui::Memory::focused);
        // A dropdown or the month picker is open: its click left nothing focused, but Enter is not for the sheet.
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let locked = self.saving.locked();
        let opening = std::mem::take(&mut self.focus_pending);
        let reveal = self.reveal_pending;
        self.reveal_pending = self.footer_height.is_none();
        // The footer grew for a failure: the area is shorter now, and the field that has the focus must not be left
        // below its edge. Only then: a user who scrolls later is not pulled back.
        let reveal_focus = self.saving.take_reveal().then_some(focused).flatten();
        let heading = ui.label(RichText::new(contents.title()).heading().strong());

        // The fields scroll when the window is short; the warning and the buttons stay in view.
        let warnings = contents.warnings(known);
        let room = ui.ctx().content_rect().height()
            - 2.0 * (WINDOW_GAP + PADDING)
            - heading.rect.height()
            - ui.spacing().item_spacing.y
            - self.footer_height.unwrap_or(0.0);
        // The area is as tall as the fields (last frame's height) or as the window allows. Both limits are set: the modal's
        // free height grows a few points per frame while it centres itself, and `auto_shrink` would follow it.
        let height = room
            .max(MIN_FIELDS_HEIGHT)
            .min(self.fields_height.unwrap_or(f32::INFINITY));
        let shown = egui::ScrollArea::vertical()
            .id_salt((C::NAME, "fields", self.opening))
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The area's limit is for its viewport: the content, the note's own area included, is as tall as it is.
                ui.set_max_height(f32::INFINITY);
                // Always wrapped, so that the layout is the same before and while saving.
                ui.add_enabled_ui(!locked, |ui| {
                    contents.fields(ui, known, self.opening, (opening, reveal));
                });
                // The rect of last frame: the fields' layout does not depend on the area's height.
                if let Some(last) = reveal_focus.and_then(|id| ui.ctx().read_response(id)) {
                    ui.scroll_to_rect(last.rect, None);
                }
            });
        if self
            .fields_height
            .is_none_or(|last| (last - shown.content_size.y).abs() > 0.5)
        {
            self.fields_height = Some(shown.content_size.y);
            ui.ctx().request_repaint();
        }

        // Several boxes would leave a short window no room for the fields: each shows one line then, with its count on
        // the title row.
        let together = warnings.len() > 1;
        let per_box = if together {
            WARNINGS_TOGETHER_LINES
        } else {
            WARNING_LINES
        };
        for warning in &warnings {
            warning_box(ui, &warning.title, &warning.lines, (per_box, together));
        }
        self.saving.status(ui, &contents.save_failed());
        let enter = enter_saves(
            focused,
            &contents.enter_fields(self.opening),
            opening || blocked || popup_open || locked || quiet,
            ui.input(enter_pressed),
        );
        let answer = self.buttons(
            ui,
            (C::NAME, shown.inner_rect.bottom()),
            (contents.editing(), contents.valid(known)),
            enter,
        );
        if answer == Answer::Save {
            self.saving.asked(focused);
        }
        answer
    }

    /// The Delete (when `editing`), Cancel and Save buttons (enabled when `valid`) of the sheet `name`, and what they
    /// and `enter` ask for. `below` is the bottom of the fields, to measure the footer (the warning and the buttons)
    /// from.
    fn buttons(
        &mut self,
        ui: &mut Ui,
        (name, below): (&'static str, f32),
        (editing, valid): (bool, bool),
        enter: bool,
    ) -> Answer {
        ui.add_space(ui.spacing().item_spacing.y);
        let locked = self.saving.locked();
        let delete = editing.then(|| Choice::new(t!("action.delete"), Look::Destructive).enabled(!locked));
        let cancel = Choice::new(t!("action.cancel"), Look::Plain).enabled(!locked);
        let save = Choice::new(t!("action.save"), Look::Emphasised).enabled(!locked && valid);
        // A scope of its own with a fixed id: the failure text and "Saving …" above the row add widgets, which would
        // move the buttons' automatic ids, and the focus remembered for after a failure names one of them.
        let row = egui::UiBuilder::new().scope_id(Id::unique((name, "buttons", self.opening)));
        let (delete, cancel, save) = ui
            .scope_builder(row, |ui| button_row_with(ui, delete.as_ref(), &cancel, &save))
            .inner;
        // The next frame leaves this much room below the fields.
        let footer = save.rect.bottom() - below;
        if self.footer_height.is_none_or(|last| (last - footer).abs() > 0.5) {
            self.footer_height = Some(footer);
            self.saving.footer_changed();
            ui.ctx().request_repaint();
        }
        if cancel.clicked() {
            Answer::Cancel
        } else if let Some(delete) = delete.filter(Response::clicked) {
            self.above.opener = Some(delete.id);
            Answer::Delete
        } else if save.clicked() || enter {
            Answer::Save
        } else {
            Answer::Open
        }
    }
}

/// What a sheet knows about the layers above it (another sheet, the delete dialog) and about the keys meant for them.
#[derive(Debug)]
struct Above {
    /// The control of the sheet that opened the first layer, which gets the keyboard focus back.
    opener: Option<Id>,
    /// Set while a layer is above the sheet, and from then on until the sheet has its focus back.
    covered: bool,
    /// Set while the Enter that was down when the sheet opened, or when it was covered last, may still be held.
    held_enter: bool,
    /// What had the keyboard focus when the sheet was last drawn.
    focus: Option<Id>,
}

impl Default for Above {
    fn default() -> Self {
        Self {
            opener: None,
            covered: false,
            held_enter: true,
            focus: None,
        }
    }
}

impl Above {
    /// Called once a frame before the sheet, whose layer is `layer`, is drawn: once no other one is above it (`blocked`
    /// is over), gives the keyboard focus back to the control that opened the first, and takes out of the input what was
    /// meant for another layer. Returns whether this frame is one of those in between, up to the one with the focus back.
    fn follow(&mut self, ctx: &Context, layer: LayerId, blocked: bool) -> bool {
        let uncovering = self.covered && !blocked;
        self.covered |= blocked;
        self.held_enter |= self.covered;
        self.held_enter &= ctx.input(|input| input.key_down(Key::Enter));
        if uncovering {
            // A quick second Enter was for the layer that closed, not for the control that gets the focus back.
            ctx.input_mut(|input| drop_presses(input, &[Key::Enter], false));
            self.uncover(ctx, layer);
        } else if !blocked {
            if self.held_enter {
                // A repeat would end the focus of a text field, or press the button that has it.
                ctx.input_mut(|input| drop_presses(input, &[Key::Enter], true));
            }
            self.keep_focus(ctx);
        }
        uncovering
    }

    /// Called once a frame after the sheet was drawn.
    fn drawn(&mut self, ctx: &Context) {
        self.focus = ctx.memory(egui::Memory::focused);
    }

    /// egui ends the focus at every Escape, the repeats of a held key included. One held since it closed a layer or a list
    /// above would so leave nothing focused, and the next Enter would save the sheet: what had the focus keeps it.
    fn keep_focus(&self, ctx: &Context) {
        if let Some(focus) = self.focus
            && ctx.input(|input| keys::repeated(input, Key::Escape))
            && ctx.memory(egui::Memory::focused).is_none()
        {
            ctx.memory_mut(|memory| memory.request_focus(focus));
        }
    }

    /// Gives the focus back as soon as egui allows it.
    fn uncover(&mut self, ctx: &Context, layer: LayerId) {
        // Only the top modal of the last frame can have the focus, so in the first frame without the layer above a
        // request would be lost.
        if ctx.memory(egui::Memory::top_modal_layer) == Some(layer) {
            self.covered = false;
            if let Some(opener) = self.opener.take() {
                ctx.memory_mut(|memory| memory.request_focus(opener));
            }
        } else {
            ctx.request_repaint();
        }
    }
}
