//! The booking sheet: add a booking or edit one (ADR 0013). A modal with the studio, type, date, times, title, the
//! customer and a note; inline errors from [`BookingDraft::validate`], a warning (not an error) while another
//! booking of the studio shares time with this one, and Delete when editing.

#[cfg(test)]
mod dropdown_tests;
#[cfg(test)]
mod enter_tests;
#[cfg(test)]
mod error_tests;
mod fields;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod focus_tests;
mod ids;
#[cfg(test)]
mod layout_tests;
mod logic;
mod saving;
#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod stored_time_tests;
#[cfg(test)]
pub(super) mod tests;
#[cfg(test)]
mod warning_tests;

use egui::accesskit::Role;
use egui::{Context, Id, Modal, RichText, TextEdit, Ui, WidgetInfo, vec2};
use std::collections::HashSet;

use oh3_core::{BookingDraft, BookingId, DetailErrors, DraftErrors, NewBooking, Quarter, TimeRange, day_range};
use rust_i18n::t;

use self::ids::{Field, Ids, Line};
pub(super) use self::logic::DeleteRequest;
use self::logic::{Outcome, end_after_moving_start, outcome, overlap_line, overlaps};
pub(super) use self::saving::SaveRequest;
use self::saving::SaveState;
use super::buttons::{Choice, Look, button_row_with};
use super::enter::{enter_pressed, enter_saves};
use super::sheet::{PADDING, WIDTH, WINDOW_GAP};
use super::{Known, Step};
use crate::calendar::format;
use crate::style::{MIN_TOUCH, keep_focus_in_view};
use crate::widgets::month_picker;

/// Width of the people field: a number of at most three digits.
const PEOPLE_WIDTH: f32 = 120.0;
/// Least height the fields' scroll area keeps in a short window.
const MIN_FIELDS_HEIGHT: f32 = 3.0 * MIN_TOUCH;

/// An open booking sheet.
#[derive(Debug)]
pub(super) struct BookingSheet {
    /// The booking being edited; `None` for a new one.
    editing: Option<BookingId>,
    /// The time the edited booking has in the store: the sheet shows it floored to quarter hours and cut at midnight, so
    /// it is kept (and checked for overlaps) while the date, the start and the end stay as they opened.
    stored: Option<TimeRange>,
    draft: BookingDraft,
    /// The draft as the sheet opened with: an edit equal to it closes without a command.
    initial: BookingDraft,
    /// The fields the user changed since the sheet opened: their errors show once they did (or after a save attempt).
    touched: HashSet<Field>,
    /// Set when Enter tried to save an invalid draft: every error shows.
    attempted: bool,
    /// Set until the first frame asked for the keyboard focus.
    focus_pending: bool,
    /// Set until a frame started with the footer's height measured: the title is scrolled into view in each frame up to
    /// that one, because the area shrinks once the footer is known.
    reveal_pending: bool,
    opening: u64,
    /// The height of the fields in the last frame; `None` before the first.
    fields_height: Option<f32>,
    /// The height of the warning and the buttons below the fields in the last frame; `None` before the first.
    footer_height: Option<f32>,
    delete: Option<DeleteRequest>,
    /// What Save asked for since the last call to [`BookingSheet::take_save`].
    save: Option<SaveRequest>,
    /// The save the sheet waits for, its failure and the focus around them.
    saving: SaveState,
}

impl BookingSheet {
    /// The sheet for `draft`: a new booking, or `editing` that booking's edit.
    pub(super) fn new(
        editing: Option<BookingId>,
        stored: Option<TimeRange>,
        draft: BookingDraft,
        opening: u64,
    ) -> Self {
        // A time that is wrong from the start shows its error at once (a stored time is checked as it is stored).
        let touched = if stored.is_none() && draft.time().is_err() {
            HashSet::from([Field::Time])
        } else {
            HashSet::new()
        };
        Self {
            editing,
            stored,
            initial: draft.clone(),
            draft,
            touched,
            attempted: false,
            focus_pending: true,
            reveal_pending: true,
            opening,
            fields_height: None,
            footer_height: None,
            delete: None,
            save: None,
            saving: SaveState::default(),
        }
    }

    /// The day the draft is on, whose bookings the sheet's overlap warning needs.
    pub(super) fn day(&self) -> TimeRange {
        day_range(self.draft.date)
    }

    /// The delete request Delete made since the last call, if any.
    pub(super) fn take_delete(&mut self) -> Option<DeleteRequest> {
        self.delete.take()
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `blocked`: a dialog is
    /// open above it, so Enter is not for the sheet.
    pub(super) fn show(&mut self, ctx: &Context, known: &Known<'_>, blocked: bool) -> Step {
        let width = WIDTH.min(ctx.content_rect().width() - 2.0 * WINDOW_GAP);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let fresh = self.saving.take_fresh();
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("booking_sheet")).frame(frame).show(ctx, |ui| {
            ui.set_width(width - 2.0 * PADDING);
            step = self.content(ui, known, (blocked, fresh));
        });
        // Escape does nothing while the save waits (the sheet cannot be left with the answer still to come), nor in the
        // frame that first shows a failure (an Escape meant for the wait would close it unseen).
        if step == Step::Open && !self.saving.locked() && !fresh && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }

    /// `blocked`: a dialog is open above the sheet; `fresh`: this frame first shows a failure.
    fn content(&mut self, ui: &mut Ui, known: &Known<'_>, (blocked, fresh): (bool, bool)) -> Step {
        let now = ui.input(|input| input.time);
        // The lock shows only when the answer is slow: a save that takes milliseconds must not flash the sheet dim.
        if self.saving.locked() && !self.saving.slow(now) {
            ui.visuals_mut().disabled_alpha = 1.0;
        }
        if let Some(id) = self.saving.take_refocus() {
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
        let ids = Ids::new(self.opening);
        let title = if self.editing.is_some() {
            t!("booking.edit_title")
        } else {
            t!("booking.new_title")
        };
        let heading = ui.label(RichText::new(title).heading().strong());

        // The fields scroll when the window is short; the warning and the buttons stay in view.
        let lines = self.overlap_lines(known);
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
            .id_salt(("booking_fields", self.opening))
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The area's limit is for its viewport: the content, the note's own area included, is as tall as it is.
                ui.set_max_height(f32::INFINITY);
                // Always wrapped, so that the layout is the same before and while saving.
                ui.add_enabled_ui(!locked, |ui| self.fields(ui, known, &ids, (opening, reveal)));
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

        if !lines.is_empty() {
            fields::overlap_box(ui, &lines);
        }
        self.status(ui);
        let outcome = self.outcome();
        let step = self.buttons(
            ui,
            (&outcome, shown.inner_rect.bottom()),
            enter_saves(
                focused,
                &ids.enter_fields(),
                opening || blocked || popup_open || locked || fresh,
                ui.input(enter_pressed),
            ),
        );
        if self.save.is_some() {
            self.saving.asked(focused);
        }
        step
    }

    /// The Delete, Cancel and Save buttons, and what Save or Enter does.
    /// `below` is the bottom of the fields, to measure the footer (the warning and the buttons) from.
    fn buttons(&mut self, ui: &mut Ui, (outcome, below): (&Outcome, f32), enter: bool) -> Step {
        ui.add_space(ui.spacing().item_spacing.y);
        let locked = self.saving.locked();
        let delete = self
            .editing
            .map(|_| Choice::new(t!("action.delete"), Look::Destructive).enabled(!locked));
        let cancel = Choice::new(t!("action.cancel"), Look::Plain).enabled(!locked);
        let save = Choice::new(t!("action.save"), Look::Emphasised).enabled(!locked && *outcome != Outcome::Invalid);
        // A scope of its own with a fixed id: the failure text and "Saving …" above the row add widgets, which would
        // move the buttons' automatic ids, and the focus remembered for after a failure names one of them.
        let row = egui::UiBuilder::new().scope_id(Id::unique(("booking_buttons", self.opening)));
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
            return Step::Close(None);
        }
        if let (Some(delete), Some(id)) = (delete, self.editing)
            && delete.clicked()
        {
            self.delete = Some(self.delete_request(id));
            return Step::Open;
        }
        if !(save.clicked() || enter) {
            return Step::Open;
        }
        match outcome {
            // Save is disabled while the draft is invalid, so only Enter gets here: it shows every error.
            Outcome::Invalid => {
                self.attempted = true;
                Step::Open
            }
            Outcome::Unchanged => Step::Close(None),
            Outcome::Send(booking) => {
                self.save = Some(SaveRequest {
                    editing: self.editing,
                    booking: booking.clone(),
                });
                Step::Open
            }
        }
    }

    /// What Save does now.
    fn outcome(&self) -> Outcome {
        outcome(self.editing, self.check(), self.draft == self.initial)
    }

    /// The stored time of the edited booking while the user left the date, the start and the end alone.
    fn kept_time(&self) -> Option<TimeRange> {
        let same = (self.draft.date, self.draft.start, self.draft.end)
            == (self.initial.date, self.initial.start, self.initial.end);
        self.stored.filter(|_| same)
    }

    /// The draft checked into a booking, with the stored time where the time is untouched.
    fn check(&self) -> Result<NewBooking, DraftErrors> {
        let Some(time) = self.kept_time() else {
            return self.draft.validate();
        };
        // The shown time may not be valid (a booking shorter than a quarter hour): check the rest with a valid one.
        let mut probe = self.draft.clone();
        probe.start = Quarter::new(0).unwrap_or(Quarter::END_OF_DAY);
        probe.end = Quarter::new(1).unwrap_or(Quarter::END_OF_DAY);
        probe.validate().map(|new| NewBooking { time, ..new })
    }

    /// The lines of the overlap warning: the bookings of the draft's studio that share time with it.
    fn overlap_lines(&self, known: &Known<'_>) -> Vec<String> {
        overlaps(self.editing, &self.draft, self.kept_time(), known.bookings)
            .into_iter()
            .map(|booking| overlap_line(booking, self.draft.date))
            .collect()
    }

    /// Notes that the user changed `field` when `changed`.
    fn touch(&mut self, field: Field, changed: bool) {
        if changed {
            self.touched.insert(field);
        }
    }

    /// Whether the errors of `field` show: it was edited or a save was tried.
    fn shows(&self, field: Field) -> bool {
        self.attempted || self.touched.contains(&field)
    }

    fn fields(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, show: (bool, bool)) {
        let errors = self.check().err().unwrap_or_default();
        self.studio_and_kind(ui, known, ids, &errors);
        self.when(ui, known, ids, &errors);
        self.texts(ui, ids, &errors.details, show);
        self.note(ui, ids, &errors.details);
    }

    fn studio_and_kind(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &DraftErrors) {
        let label = ui.label(t!("booking.studio"));
        if let Some(studio) =
            fields::studio_dropdown(ui, ids.combo("studio"), label.id, self.draft.studio, known.studios)
        {
            self.draft.studio = Some(studio);
            self.touch(Field::Studio, true);
        }
        let shown = self.shows(Field::Studio);
        fields::error_line(ui, errors.studio.filter(|_| shown).map(fields::studio_error));

        let label = ui.label(t!("booking.kind"));
        fields::kind_dropdown(
            ui,
            ids.combo("kind"),
            label.id,
            &mut self.draft.kind,
            known.booking_types,
        );
    }

    /// The date with its month picker, and the start and the end side by side.
    fn when(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &DraftErrors) {
        ui.label(t!("booking.date"));
        let day = format::day_label(self.draft.date);
        let date = ui.add(egui::Button::new(&day).min_size(vec2(ui.available_width(), MIN_TOUCH)));
        // The visible text is the date; a screen reader also hears which field it is.
        date.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                date.enabled(),
                t!("booking.date_button", day = day.as_str()),
            )
        });
        keep_focus_in_view(&date);
        if let Some(day) = month_picker::popup(ui, &date, self.draft.date, known.today) {
            self.draft.date = day;
            // The stored time no longer counts: its error, if any, shows.
            self.touch(Field::Time, true);
        }

        ui.columns(2, |columns| {
            let label = columns[0].label(t!("booking.start"));
            let start = self.draft.start;
            if let Some(picked) = fields::time_dropdown(
                &mut columns[0],
                ids.combo("start"),
                label.id,
                start,
                Quarter::all_starts(),
            ) {
                self.draft.end = end_after_moving_start(start, self.draft.end, picked);
                self.draft.start = picked;
                self.touch(Field::Time, true);
            }
            let label = columns[1].label(t!("booking.end"));
            if let Some(picked) = fields::time_dropdown(
                &mut columns[1],
                ids.combo("end"),
                label.id,
                self.draft.end,
                Quarter::all_ends(),
            ) {
                self.draft.end = picked;
                self.touch(Field::Time, true);
            }
        });
        let shown = self.shows(Field::Time);
        fields::error_line(ui, errors.time.filter(|_| shown).map(fields::time_error));
    }

    /// The title and the customer's group.
    fn texts(&mut self, ui: &mut Ui, ids: &Ids, errors: &DetailErrors, show: (bool, bool)) {
        self.line(ui, ids.title, (Line::Title, t!("booking.title").as_ref()), errors, show);
        ui.label(RichText::new(t!("booking.customer")).strong());
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.line(
                ui,
                ids.name,
                (Line::CustomerName, t!("booking.customer_name").as_ref()),
                errors,
                (false, false),
            );
            self.line(
                ui,
                ids.phone,
                (Line::Phone, t!("booking.phone").as_ref()),
                errors,
                (false, false),
            );
            self.line(
                ui,
                ids.email,
                (Line::Email, t!("booking.email").as_ref()),
                errors,
                (false, false),
            );
            self.line(
                ui,
                ids.people,
                (Line::People, t!("booking.people").as_ref()),
                errors,
                (false, false),
            );
        });
    }

    /// One single-line text field of the details with its error line; `focus` is (take the keyboard focus, scroll into view).
    fn line(&mut self, ui: &mut Ui, id: Id, (line, label): (Line, &str), errors: &DetailErrors, focus: (bool, bool)) {
        let field = line.field();
        let width = (line == Line::People).then_some(PEOPLE_WIDTH);
        let text = line.text(&mut self.draft.details);
        let response = fields::text_line(ui, id, label, text, width, focus);
        self.touch(field, response.changed());
        let shown = self.shows(field);
        fields::error_line(ui, field.error(errors).filter(|_| shown).map(fields::field_error));
    }

    /// The note: four rows, growing to eight, then scrolling.
    fn note(&mut self, ui: &mut Ui, ids: &Ids, errors: &DetailErrors) {
        let label = ui.label(t!("booking.note"));
        let row = ui.text_style_height(&egui::TextStyle::Body);
        let area = egui::ScrollArea::vertical()
            .id_salt(("booking_note_scroll", ids.opening))
            .max_height(row * fields::NOTE_MAX_ROWS + 16.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.draft.details.note)
                        .id(ids.note)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(12, 8)),
                )
                .labelled_by(label.id)
            });
        let field = area.inner;
        if field.gained_focus() {
            // The part of the note its area shows: the field's own rect is the whole text.
            ui.scroll_to_rect(area.inner_rect, None);
        }
        self.touch(Field::Note, field.changed());
        let shown = self.shows(Field::Note);
        fields::error_line(ui, Field::Note.error(errors).filter(|_| shown).map(fields::field_error));
    }
}
