//! The entry sheet: add an entry or edit one (ADR 0013). A modal with the title, studio, type, date, times, booking,
//! customer and a note; inline errors from [`EntryDraft::validate`] and for a deleted customer, warnings (not errors) on a
//! rest day (ADR 0028), while another entry of the studio shares time with this one and while too few people work for it
//! (ADR 0018), and Delete when editing.

mod booking;
#[cfg(test)]
mod booking_tests;
#[cfg(test)]
mod customer_tests;
#[cfg(test)]
mod deleted_customer_tests;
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
#[cfg(test)]
mod hint_tests;
mod ids;
#[cfg(test)]
mod layout_tests;
mod logic;
#[cfg(test)]
mod nobody_free_tests;
#[cfg(test)]
mod open_booking_tests;
#[cfg(test)]
mod rest_day_tests;
#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod staffing_tests;
#[cfg(test)]
mod stored_time_tests;
#[cfg(test)]
pub(super) mod tests;
mod text_fields;
#[cfg(test)]
mod warning_tests;

use egui::{Context, Id, RichText, Ui};
use std::collections::HashSet;

use oh3_core::{
    Booking, BookingId, CustomerId, DraftErrors, EntryDraft, EntryId, EntryLink, NewEntry, Quarter, TimeRange,
    day_range, entry_upcoming_for,
};
use rust_i18n::t;

use self::booking::booking_in;
use self::ids::{Field, Ids};
pub(super) use self::logic::DeleteRequest;
use self::logic::{Outcome, end_after_moving_start, outcome, overlap_line, overlaps, rest_day_lines, staffing_lines};
use super::booking_sheet::Preset;
use super::fields as common;
use super::saving::{SaveState, WaitingSheet};
use super::sheet::PADDING;
use super::sheet_frame::{Answer, Contents, SheetFrame, Warning, WarningLine};
use super::{Known, Step};
use oh3_ui::widgets::customer_picker::{Choice, CustomerPicker};

/// The narrowest sheet, in points, with the studio and the type side by side.
const SIDE_BY_SIDE: f32 = 360.0;

/// Space between the fields, and between a label and its field, in points: a little less than in the other sheets, so that
/// the sheet of a new entry does not scroll in the default window (800 points high), also while it says that it is saving.
const FIELD_GAP: f32 = 7.0;

/// The entry Save asks the dialogs to send: the one being edited, if any, and its checked values.
#[derive(Debug)]
pub(super) struct SaveRequest {
    pub(super) editing: Option<EntryId>,
    pub(super) entry: Box<NewEntry>,
}

/// An open entry sheet.
#[derive(Debug)]
pub(super) struct EntrySheet {
    frame: SheetFrame,
    form: Form,
    delete: Option<DeleteRequest>,
    /// What Save asked for since the last call to [`EntrySheet::take_save`].
    save: Option<SaveRequest>,
    /// The booking the sheet closed for, to open it.
    opened: Option<BookingId>,
    /// The booking to add, asked for since the last call to [`EntrySheet::take_new_booking`].
    new_booking: Option<Preset>,
}

impl EntrySheet {
    /// The sheet for `draft`: a new entry, or `editing` that entry's edit.
    pub(super) fn new(editing: Option<EntryId>, stored: Option<TimeRange>, draft: EntryDraft, opening: u64) -> Self {
        Self {
            frame: SheetFrame::new(opening),
            form: Form::new(editing, stored, draft),
            delete: None,
            save: None,
            opened: None,
            new_booking: None,
        }
    }

    /// The day the draft is on and the kept time, if there is one (it may run over midnight), whose entries the sheet's
    /// warnings need.
    pub(super) fn watched_range(&self) -> TimeRange {
        let day = day_range(self.form.draft.date);
        let Some(kept) = self.form.kept_time() else {
            return day;
        };
        TimeRange::new(day.start().min(kept.start()), day.end().max(kept.end())).unwrap_or(day)
    }

    /// The delete request Delete made since the last call, if any.
    pub(super) fn take_delete(&mut self) -> Option<DeleteRequest> {
        self.delete.take()
    }

    /// The save Save (or Enter) asked for since the last call, if any.
    pub(super) fn take_save(&mut self) -> Option<SaveRequest> {
        self.save.take()
    }

    /// The booking to open, when the sheet has just closed for that.
    pub(super) fn take_opened(&mut self) -> Option<BookingId> {
        self.opened.take()
    }

    /// What the booking starts with that the user asked to add since the last call, if they did.
    pub(super) fn take_new_booking(&mut self) -> Option<Preset> {
        self.new_booking.take()
    }

    /// The booking the user asked to add was saved as `booking`, its customer's name being `customer`: the entry is part of
    /// it.
    pub(super) fn booking_added(&mut self, booking: Booking, customer: String) {
        self.form.draft.link = EntryLink::Booking(booking.id);
        self.form.customer.added(booking.customer, customer);
        self.form.added = Some(booking);
    }

    /// The name of the customer the user asked to add since the last call, if they did: it may be empty.
    pub(super) fn take_new_customer(&mut self) -> Option<String> {
        self.form.new_customer.take()
    }

    /// The customer the user asked to add was saved as `id` with the name `name`: the entry is for them.
    pub(super) fn customer_added(&mut self, id: CustomerId, name: String) {
        self.form.draft.link = EntryLink::Standalone(Some(id));
        self.form.customer.added(id, name);
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `blocked`: another sheet or
    /// a dialog is open above it, so no key is for this one.
    pub(super) fn show(&mut self, ctx: &Context, known: &Known<'_>, blocked: bool) -> Step {
        let answer = self.frame.show(ctx, known, blocked, &mut self.form);
        if self.form.new_customer.is_some() {
            self.frame.opens_another(self.form.customer.button());
        }
        if std::mem::take(&mut self.form.add_booking) {
            self.frame.opens_another(self.form.dropdown);
            self.new_booking = Some(self.form.preset(known.directory));
        }
        // Checked after the fields ran: what was typed in this frame is a change too.
        let open = self.form.open_booking.take();
        if let Some(id) = open.filter(|_| !self.form.changed()) {
            self.opened = Some(id);
            return Step::Close(None);
        }
        match answer {
            Answer::Open => Step::Open,
            Answer::Cancel => Step::Close(None),
            Answer::Delete => {
                self.delete = self
                    .form
                    .editing
                    .map(|id| self.form.delete_request(id, known.directory));
                Step::Open
            }
            Answer::Save => match self.form.outcome(known) {
                // Save is disabled while the draft is invalid, so only Enter gets here: it shows every error.
                Outcome::Invalid => {
                    self.form.attempted = true;
                    Step::Open
                }
                Outcome::Unchanged => Step::Close(None),
                Outcome::Send(entry) => {
                    self.save = Some(SaveRequest {
                        editing: self.form.editing,
                        entry,
                    });
                    Step::Open
                }
            },
        }
    }
}

/// What the sheet edits: the draft and what its checks and errors depend on.
#[derive(Debug)]
struct Form {
    /// The entry being edited; `None` for a new one.
    editing: Option<EntryId>,
    /// The time the edited entry has in the store: the sheet shows it floored to quarter hours and cut at midnight, so
    /// it is kept (and checked for overlaps) while the date, the start and the end stay as they opened.
    stored: Option<TimeRange>,
    draft: EntryDraft,
    customer: CustomerPicker,
    /// The name of a customer to add, asked for since the last call to [`EntrySheet::take_new_customer`].
    new_customer: Option<String>,
    /// The booking the user asked to open in this frame.
    open_booking: Option<BookingId>,
    /// Whether the user asked to add a booking in this frame.
    add_booking: bool,
    /// The booking added last from here. The app also puts it into the `Directory` when its save is answered, so this
    /// only counts where no app does (the tests of `Dialogs` alone).
    added: Option<Booking>,
    /// The id of the booking's dropdown as it was last drawn.
    dropdown: Option<Id>,
    /// The draft as the sheet opened with: an edit equal to it closes without a command.
    initial: EntryDraft,
    /// The fields the user changed since the sheet opened: their errors show once they did (or after a save attempt).
    touched: HashSet<Field>,
    /// Set when Enter tried to save an invalid draft: every error shows.
    attempted: bool,
}

impl Contents for Form {
    const NAME: &'static str = "entry";

    fn title(&self) -> String {
        if self.editing.is_some() {
            t!("entry.edit_title")
        } else {
            t!("entry.new_title")
        }
        .into_owned()
    }

    /// The rest days the draft's time is on ([`rest_day_lines`]), then the entries of its studio that share time with
    /// it, then, for a draft of a type that binds a person or needs somebody free (also an unknown type or none; never a
    /// marker type), those it has staffing trouble with ([`staffing_lines`]).
    fn warnings(&self, known: &Known<'_>) -> Vec<Warning> {
        let overlaps: Vec<WarningLine> = overlaps(
            self.editing,
            &self.draft,
            self.kept_time(),
            known.entries,
            known.directory,
        )
        .into_iter()
        .map(|entry| WarningLine::plain(overlap_line(entry, self.draft.date, known.directory)))
        .collect();
        let staffing = staffing_lines(self.editing, &self.draft, self.kept_time(), known);
        let rest_days = rest_day_lines(&self.draft, self.kept_time(), known);
        let mut warnings = Vec::new();
        if !rest_days.is_empty() {
            warnings.push(Warning {
                title: t!("calendar.rest_day").into_owned(),
                lines: rest_days,
            });
        }
        if !overlaps.is_empty() {
            warnings.push(Warning {
                title: t!("entry.overlap").into_owned(),
                lines: overlaps,
            });
        }
        if let Some(planning) = known.planning.filter(|_| !staffing.is_empty()) {
            warnings.push(Warning {
                title: t!("entry.staffing_title", count = planning.people.get()).into_owned(),
                lines: staffing,
            });
        }
        warnings
    }

    fn fields(&mut self, ui: &mut Ui, known: &Known<'_>, opening: u64, focus: (bool, bool)) {
        let ids = Ids::new(opening);
        let errors = self.check().err().unwrap_or_default();
        ui.spacing_mut().item_spacing.y = FIELD_GAP;
        self.title_field(ui, known, &ids, &errors.details, focus);
        self.studio_and_kind(ui, known, &ids, &errors);
        self.when(ui, known, &ids, &errors);
        self.booking(ui, known, &ids);
        self.customer(ui, known, &ids);
        self.note(ui, &ids, &errors.details);
    }

    fn enter_fields(&self, opening: u64) -> Vec<Id> {
        vec![Ids::new(opening).title]
    }

    fn valid(&self, known: &Known<'_>) -> bool {
        self.outcome(known) != Outcome::Invalid
    }

    fn editing(&self) -> bool {
        self.editing.is_some()
    }

    fn save_failed(&self) -> String {
        t!("entry.save_failed").into_owned()
    }
}

impl Form {
    fn new(editing: Option<EntryId>, stored: Option<TimeRange>, draft: EntryDraft) -> Self {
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
            customer: CustomerPicker::default(),
            new_customer: None,
            open_booking: None,
            add_booking: false,
            added: None,
            dropdown: None,
            touched,
            attempted: false,
        }
    }

    /// What Save does now.
    fn outcome(&self, known: &Known<'_>) -> Outcome {
        outcome(self.editing, self.check(), self.refused(known), !self.changed())
    }

    /// Whether the draft is refused for a deleted customer: it would become an upcoming entry of theirs, its own or its
    /// booking's (ADR 0014). Not as long as its time is not valid.
    fn refused(&self, known: &Known<'_>) -> bool {
        let upcoming_for = |link, time: Option<TimeRange>| {
            let booking = booking_in(link).and_then(|id| self.known_booking(id, known.directory));
            entry_upcoming_for(link, &time?, booking, known.today)
        };
        let before = upcoming_for(self.initial.link, self.stored);
        let time = self.kept_time().or_else(|| self.draft.time().ok());
        known.directory.refuses(before, upcoming_for(self.draft.link, time))
    }

    /// Whether the draft is another than the sheet opened with.
    fn changed(&self) -> bool {
        self.draft != self.initial
    }

    /// The stored time of the edited entry while the user left the date, the start and the end alone.
    fn kept_time(&self) -> Option<TimeRange> {
        let same = (self.draft.date, self.draft.start, self.draft.end)
            == (self.initial.date, self.initial.start, self.initial.end);
        self.stored.filter(|_| same)
    }

    /// The draft checked into an entry, with the stored time where the time is untouched.
    fn check(&self) -> Result<NewEntry, DraftErrors> {
        let Some(time) = self.kept_time() else {
            return self.draft.validate();
        };
        // The shown time may not be valid (an entry shorter than a quarter hour): check the rest with a valid one.
        let mut probe = self.draft.clone();
        probe.start = Quarter::new(0).unwrap_or(Quarter::END_OF_DAY);
        probe.end = Quarter::new(1).unwrap_or(Quarter::END_OF_DAY);
        probe.validate().map(|new| NewEntry { time, ..new })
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

    /// The studio and the type, side by side, or under each other in a narrow sheet.
    fn studio_and_kind(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &DraftErrors) {
        if ui.available_width() + 2.0 * PADDING >= SIDE_BY_SIDE {
            ui.columns(2, |columns| {
                self.studio(&mut columns[0], known, ids, errors);
                self.kind(&mut columns[1], known, ids);
            });
        } else {
            self.studio(ui, known, ids, errors);
            self.kind(ui, known, ids);
        }
    }

    fn studio(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &DraftErrors) {
        let label = ui.label(t!("entry.studio"));
        if let Some(studio) =
            fields::studio_dropdown(ui, ids.combo("studio"), label.id, self.draft.studio, known.studios)
        {
            self.draft.studio = Some(studio);
            self.touch(Field::Studio, true);
        }
        let shown = self.shows(Field::Studio);
        common::error_line(ui, errors.studio.filter(|_| shown).map(fields::studio_error));
    }

    fn kind(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids) {
        let label = ui.label(t!("entry.kind"));
        fields::kind_dropdown(ui, ids.combo("kind"), label.id, &mut self.draft.kind, known.entry_types);
    }

    /// The date with its month picker, and the start and the end side by side.
    fn when(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &DraftErrors) {
        // An entry of a booking is always on the booking's day (ADR 0014).
        let fixed = booking_in(self.draft.link).is_some();
        if let Some(day) = common::date_field(ui, self.draft.date, known.today, fixed) {
            self.draft.date = day;
            // The stored time no longer counts: its error, if any, shows.
            self.touch(Field::Time, true);
        }
        if fixed {
            ui.label(RichText::new(t!("entry.date_fixed")).small().weak());
        }

        ui.columns(2, |columns| {
            let label = columns[0].label(t!("entry.start"));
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
            let label = columns[1].label(t!("entry.end"));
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
        common::error_line(ui, errors.time.filter(|_| shown).map(fields::time_error));
    }

    /// Who the entry is for, picked here. None for an entry in a booking: the booking's item names its customer and
    /// people already. Under it, or under the booking, the error of a deleted customer.
    fn customer(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids) {
        let error = match self.draft.link {
            EntryLink::Standalone(_) => t!("customer.error_deleted"),
            EntryLink::Booking(_) => t!("customer.error_deleted_booking"),
        };
        if let EntryLink::Standalone(customer) = self.draft.link {
            ui.label(t!("customer.field"));
            match self.customer.show(ui, ids.customer, customer, false, known.directory) {
                Some(Choice::Picked(customer)) => {
                    self.draft.link = EntryLink::Standalone(customer);
                    // The title above has drawn its placeholder from the customer before the pick: draw this frame again.
                    ui.ctx().request_discard("title placeholder");
                }
                Some(Choice::New(name)) => self.new_customer = Some(name),
                None => {}
            }
        }
        common::error_line(ui, self.refused(known).then(|| error.into_owned()));
    }
}

impl WaitingSheet for EntrySheet {
    fn saving(&self) -> &SaveState {
        &self.frame.saving
    }

    fn saving_mut(&mut self) -> &mut SaveState {
        &mut self.frame.saving
    }
}
