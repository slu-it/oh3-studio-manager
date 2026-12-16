//! The booking sheet: add a booking or edit one (ADR 0014). A modal with the customer, the day, the status, the number of
//! people, a title and a note; inline errors from [`BookingDraft::validate`] and for a deleted customer, a hint while a
//! changed day moves the booking's entries along, and Delete when editing.

mod ids;
mod logic;
#[cfg(test)]
pub(super) mod tests;

use std::collections::HashSet;

use egui::{Context, Id, RichText, Ui};
use jiff::civil::Date;
use oh3_core::{Booking, BookingDraft, BookingErrors, BookingId, BookingStatus, CustomerId, NewBooking};
use rust_i18n::t;

use self::ids::{Field, Ids};
pub(in crate::dialogs) use self::logic::live_with_deleted_customer;
use self::logic::{Outcome, outcome, refused};
use super::fields as common;
use super::saving::{SaveState, WaitingSheet};
use super::sheet_frame::{Answer, Contents, SheetFrame, Warning};
use super::{Known, Step};
use crate::app::directory::Directory;
use crate::widgets::customer_picker::{Choice, CustomerPicker, name_of};
use crate::widgets::status_dropdown;

/// The booking Save asks the dialogs to send: the one being edited, if any, and its checked values.
#[derive(Debug)]
pub(super) struct SaveRequest {
    pub(super) editing: Option<BookingId>,
    pub(super) booking: Box<NewBooking>,
}

/// What a booking starts with that is added from the sheet of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Preset {
    /// The entry's day, which the booking keeps.
    pub(super) day: Date,
    /// The customer and their name, for as long as the list of customers lacks them.
    pub(super) customer: Option<(CustomerId, String)>,
}

/// What Delete asks the dialogs to confirm: the booking by its customer and day, with the entries that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DeleteRequest {
    pub(super) id: BookingId,
    /// The customer's name as the app shows it.
    pub(super) customer: String,
    pub(super) day: Date,
    /// Whether the booking is cancelled: its entries are not in the calendar, and go with it.
    pub(super) cancelled: bool,
    pub(super) entries: usize,
}

impl DeleteRequest {
    /// The request for booking `id` of `customer` on `day` with `status`, which has `entries`.
    pub(super) fn new(
        directory: &Directory,
        (id, customer, day, status): (BookingId, Option<CustomerId>, Date, BookingStatus),
        entries: usize,
    ) -> Self {
        Self {
            id,
            customer: name_of(directory, customer),
            day,
            cancelled: !status.occupies(),
            entries,
        }
    }
}

/// An open booking sheet.
#[derive(Debug)]
pub(super) struct BookingSheet {
    frame: SheetFrame,
    form: Form,
    delete: Option<DeleteRequest>,
    /// What Save asked for since the last call to [`BookingSheet::take_save`].
    save: Option<SaveRequest>,
    /// The booking Save asked for last, and the name of its customer.
    sent: Option<(NewBooking, String)>,
}

impl BookingSheet {
    /// The sheet for a new booking, filled in as `draft`.
    pub(super) fn add(draft: BookingDraft, opening: u64) -> Self {
        Self::new(None, false, draft, opening)
    }

    /// The sheet for a new booking that an entry's sheet asks for: on the entry's day, which cannot be changed here.
    pub(super) fn add_for_entry(preset: Preset, opening: u64) -> Self {
        let Preset { day, customer } = preset;
        let draft = BookingDraft {
            customer: customer.as_ref().map(|(id, _)| *id),
            ..BookingDraft::on(day)
        };
        let mut sheet = Self::add(draft, opening);
        sheet.form.day_fixed = true;
        if let Some((id, name)) = customer {
            sheet.form.customer.added(id, name);
        }
        sheet
    }

    /// The sheet for editing `booking`; `tolerated`: it may keep its deleted customer, as it was live with them when it
    /// opened ([`live_with_deleted_customer`]).
    pub(super) fn edit(booking: &Booking, tolerated: bool, opening: u64) -> Self {
        Self::new(
            Some(booking.id),
            tolerated,
            BookingDraft::from_booking(booking),
            opening,
        )
    }

    fn new(editing: Option<BookingId>, tolerated: bool, draft: BookingDraft, opening: u64) -> Self {
        Self {
            frame: SheetFrame::new(opening),
            form: Form {
                editing,
                tolerated,
                day_fixed: false,
                initial: draft.clone(),
                draft,
                customer: CustomerPicker::default(),
                new_customer: None,
                touched: HashSet::new(),
                attempted: false,
            },
            delete: None,
            save: None,
            sent: None,
        }
    }

    /// Picks `status`, as the user could in its dropdown.
    pub(super) fn pick_status(&mut self, status: BookingStatus) {
        self.form.draft.status = status;
    }

    /// The booking Save sent last, stored as `id`, and the name of its customer.
    pub(super) fn saved_as(&self, id: BookingId) -> Option<(Booking, String)> {
        let (sent, customer) = self.sent.clone()?;
        let booking = Booking {
            id,
            customer: sent.customer,
            day: sent.day,
            status: sent.status,
            details: sent.details,
        };
        Some((booking, customer))
    }

    /// The delete request Delete made since the last call, if any.
    pub(super) fn take_delete(&mut self) -> Option<DeleteRequest> {
        self.delete.take()
    }

    /// The save Save (or Enter) asked for since the last call, if any.
    pub(super) fn take_save(&mut self) -> Option<SaveRequest> {
        self.save.take()
    }

    /// The name of the customer the user asked to add since the last call, if they did: it may be empty.
    pub(super) fn take_new_customer(&mut self) -> Option<String> {
        self.form.new_customer.take()
    }

    /// The customer the user asked to add was saved as `id` with the name `name`: the booking is for them.
    pub(super) fn customer_added(&mut self, id: CustomerId, name: String) {
        self.form.draft.customer = Some(id);
        self.form.customer.added(id, name);
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `blocked`: another sheet or
    /// a dialog is open above it, so no key is for this one.
    pub(super) fn show(&mut self, ctx: &Context, known: &Known<'_>, blocked: bool) -> Step {
        let answer = self.frame.show(ctx, known, blocked, &mut self.form);
        if self.form.new_customer.is_some() {
            self.frame.opens_another(self.form.customer.button());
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
                Outcome::Send(booking) => {
                    let customer = self.form.customer.name(booking.customer, known.directory);
                    self.sent = Some(((*booking).clone(), customer));
                    self.save = Some(SaveRequest {
                        editing: self.form.editing,
                        booking,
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
    /// The booking being edited; `None` for a new one.
    editing: Option<BookingId>,
    /// Whether the booking may keep a deleted customer: it was active and upcoming with them when the sheet opened.
    tolerated: bool,
    /// Whether the day cannot be changed: it is the day of the entry the booking is added for.
    day_fixed: bool,
    /// The draft as the sheet opened with: an edit equal to it closes without a command, and its day tells whether the
    /// entries move.
    initial: BookingDraft,
    draft: BookingDraft,
    customer: CustomerPicker,
    /// The name of a customer to add, asked for since the last call to [`BookingSheet::take_new_customer`].
    new_customer: Option<String>,
    /// The fields the user changed since the sheet opened: their errors show once they did (or after a save attempt).
    touched: HashSet<Field>,
    /// Set when Enter tried to save an invalid draft: every error shows.
    attempted: bool,
}

impl Contents for Form {
    const NAME: &'static str = "booking";

    fn title(&self) -> String {
        if self.editing.is_some() {
            t!("booking.edit_title")
        } else {
            t!("booking.new_title")
        }
        .into_owned()
    }

    fn warning(&self, _known: &Known<'_>) -> Option<Warning> {
        None
    }

    fn fields(&mut self, ui: &mut Ui, known: &Known<'_>, opening: u64, focus: (bool, bool)) {
        let ids = Ids::new(opening);
        let errors = self.draft.validate().err().unwrap_or_default();
        self.customer_field(ui, known, &ids, &errors);
        self.date(ui, known);

        let label = ui.label(t!("booking.status_title"));
        let selected = Some(self.draft.status);
        if let Some(status_dropdown::Choice::Status(status)) =
            status_dropdown::show(ui, (ids.status, ui.available_width()), Some(label.id), selected, None)
        {
            self.draft.status = status;
        }

        let response = common::text_line(
            ui,
            ids.people,
            &t!("booking.people"),
            &mut self.draft.text.people,
            (false, false),
        );
        self.touch(Field::People, response.changed());
        let shown = self.shows(Field::People);
        common::error_line(ui, errors.people.filter(|_| shown).map(common::field_error));

        let response = common::text_line(ui, ids.title, &t!("booking.title"), &mut self.draft.text.title, focus);
        self.touch(Field::Title, response.changed());
        let shown = self.shows(Field::Title);
        common::error_line(ui, errors.title.filter(|_| shown).map(common::field_error));

        let scroll = Id::unique(("booking_note_scroll", opening));
        let response = common::note_field(ui, ids.note, scroll, &t!("booking.note"), &mut self.draft.text.note);
        self.touch(Field::Note, response.changed());
        let shown = self.shows(Field::Note);
        common::error_line(ui, errors.note.filter(|_| shown).map(common::field_error));
    }

    fn enter_fields(&self, opening: u64) -> Vec<Id> {
        let ids = Ids::new(opening);
        vec![ids.people, ids.title]
    }

    fn valid(&self, known: &Known<'_>) -> bool {
        self.outcome(known) != Outcome::Invalid
    }

    fn editing(&self) -> bool {
        self.editing.is_some()
    }

    fn save_failed(&self) -> String {
        t!("booking.save_failed").into_owned()
    }
}

impl Form {
    /// The customer: the label, the picker and, under it, the error of no customer.
    fn customer_field(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids, errors: &BookingErrors) {
        ui.label(t!("customer.field"));
        match self
            .customer
            .show(ui, ids.customer, self.draft.customer, true, known.directory)
        {
            Some(Choice::Picked(customer)) => {
                self.draft.customer = customer;
                self.touch(Field::Customer, true);
            }
            Some(Choice::New(name)) => self.new_customer = Some(name),
            None => {}
        }
        let shown = self.shows(Field::Customer);
        common::error_line(
            ui,
            (errors.customer && shown).then(|| t!("booking.error_customer").into_owned()),
        );
        // Of the draft as the frame began: a change of the status or the day shows it in the next frame.
        common::error_line(
            ui,
            self.refused(known)
                .then(|| t!("booking.error_customer_deleted").into_owned()),
        );
    }

    /// The date, and under it the hint that the entries move along when the day is not the stored one.
    fn date(&mut self, ui: &mut Ui, known: &Known<'_>) {
        if let Some(day) = common::date_field(ui, self.draft.day, known.today, self.day_fixed) {
            self.draft.day = day;
        }
        if self.draft.day != self.initial.day {
            let count = self.entries(known.directory);
            if let Some(hint) = logic::moves_along(count) {
                ui.label(RichText::new(hint).weak());
            }
        }
    }

    /// How many entries the booking being edited has.
    fn entries(&self, directory: &Directory) -> usize {
        self.editing
            .and_then(|id| directory.booking(id))
            .map_or(0, |summary| summary.entries.len())
    }

    /// Whether the draft's customer is deleted, as far as the app knows.
    fn customer_deleted(&self, directory: &Directory) -> bool {
        self.draft
            .customer
            .and_then(|id| directory.customer(id))
            .is_some_and(|customer| customer.archived)
    }

    /// Whether the draft is refused for its deleted customer.
    fn refused(&self, known: &Known<'_>) -> bool {
        let draft = &self.draft;
        refused(
            self.customer_deleted(known.directory),
            draft.status,
            draft.day,
            known.today,
            self.tolerated,
        )
    }

    /// What Save does now.
    fn outcome(&self, known: &Known<'_>) -> Outcome {
        outcome(
            self.draft.validate(),
            self.refused(known),
            self.editing.is_some(),
            self.draft == self.initial,
        )
    }

    /// What Delete asks to confirm: the booking as the sheet opened with it, and the entries the list has now.
    fn delete_request(&self, id: BookingId, directory: &Directory) -> DeleteRequest {
        let initial = &self.initial;
        let entries = directory.booking(id).map_or(0, |summary| summary.entries.len());
        DeleteRequest::new(directory, (id, initial.customer, initial.day, initial.status), entries)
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
}

impl WaitingSheet for BookingSheet {
    fn saving(&self) -> &SaveState {
        &self.frame.saving
    }

    fn saving_mut(&mut self) -> &mut SaveState {
        &mut self.frame.saving
    }
}
