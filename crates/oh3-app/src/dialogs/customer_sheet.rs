//! The customer sheet: add a customer or edit one (ADR 0014). A modal with the name, email, phone and notes; inline
//! errors from [`CustomerDetails::parse`] and for an email another customer has, a warning (not an error) for similar
//! customers, and Delete when editing.

#[cfg(test)]
mod guard_tests;
mod ids;
mod logic;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use egui::{Context, Id, Ui};
use oh3_core::{Customer, CustomerDetails, CustomerId, FieldError, NameError, RawCustomer};
use rust_i18n::t;

use self::ids::{Field, Ids};
use self::logic::{Checked, Outcome, check, outcome, similar_to};
use super::fields as common;
use super::saving::{SaveState, WaitingSheet};
use super::sheet_frame::{Answer, Contents, SheetFrame, Warning, WarningLine};
use super::{Known, Step};
use crate::contact;

/// The customer Save asks the dialogs to send: the one being edited, if any, and its checked data.
#[derive(Debug)]
pub(super) struct SaveRequest {
    pub(super) editing: Option<CustomerId>,
    pub(super) customer: Box<CustomerDetails>,
}

/// What Delete asks the dialogs to confirm: the customer as it was when the sheet opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DeleteRequest {
    pub(super) id: CustomerId,
    pub(super) name: String,
}

/// An open customer sheet.
#[derive(Debug)]
pub(super) struct CustomerSheet {
    frame: SheetFrame,
    form: Form,
    delete: Option<DeleteRequest>,
    /// What Save asked for since the last call to [`CustomerSheet::take_save`].
    save: Option<SaveRequest>,
    /// The name of the customer in the last save, as it is stored.
    saved_name: String,
}

impl CustomerSheet {
    /// The sheet for a new customer with the name `name`, which may be empty.
    pub(super) fn add(name: String, opening: u64) -> Self {
        let draft = RawCustomer {
            name,
            ..RawCustomer::default()
        };
        let mut sheet = Self::new(None, draft, opening);
        // A name that came with the sheet counts as typed: what is wrong with it shows at once.
        let given = !sheet.form.draft.name.is_empty();
        sheet.form.touch(Field::Name, given);
        sheet
    }

    /// The sheet for editing `customer`.
    pub(super) fn edit(customer: Customer, opening: u64) -> Self {
        let draft = RawCustomer::from(&customer.details);
        Self::new(Some(customer), draft, opening)
    }

    fn new(editing: Option<Customer>, draft: RawCustomer, opening: u64) -> Self {
        Self {
            frame: SheetFrame::new(opening),
            form: Form {
                editing,
                draft,
                touched: HashSet::new(),
                attempted: false,
            },
            delete: None,
            save: None,
            saved_name: String::new(),
        }
    }

    /// The name of the customer in the last save, as it is stored: the list of customers may come later than the answer.
    pub(super) fn saved_name(&self) -> &str {
        &self.saved_name
    }

    /// The delete request Delete made since the last call, if any.
    pub(super) fn take_delete(&mut self) -> Option<DeleteRequest> {
        self.delete.take()
    }

    /// The save Save (or Enter) asked for since the last call, if any.
    pub(super) fn take_save(&mut self) -> Option<SaveRequest> {
        self.save.take()
    }

    /// Draws the sheet as a modal over everything and reports whether the user closed it. `blocked`: another sheet or
    /// a dialog is open above it, so no key is for this one.
    pub(super) fn show(&mut self, ctx: &Context, known: &Known<'_>, blocked: bool) -> Step {
        match self.frame.show(ctx, known, blocked, &mut self.form) {
            Answer::Open => Step::Open,
            Answer::Cancel => Step::Close(None),
            Answer::Delete => {
                self.delete = self.form.editing.as_ref().map(|stored| DeleteRequest {
                    id: stored.id,
                    name: stored.details.name().to_owned(),
                });
                Step::Open
            }
            Answer::Save => match self.form.outcome(known) {
                // Save is disabled while the draft is invalid, so only Enter gets here: it shows every error.
                Outcome::Invalid => {
                    self.form.attempted = true;
                    Step::Open
                }
                Outcome::Unchanged => Step::Close(None),
                Outcome::Send(customer) => {
                    customer.name().clone_into(&mut self.saved_name);
                    self.save = Some(SaveRequest {
                        editing: self.form.editing.as_ref().map(|stored| stored.id),
                        customer,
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
    /// The customer being edited as stored; `None` for a new one.
    editing: Option<Customer>,
    draft: RawCustomer,
    /// The fields the user changed since the sheet opened: their errors show once they did (or after a save attempt).
    touched: HashSet<Field>,
    /// Set when Enter tried to save an invalid draft: every error shows.
    attempted: bool,
}

impl Contents for Form {
    const NAME: &'static str = "customer";

    fn title(&self) -> String {
        if self.editing.is_some() {
            t!("customer.edit_title")
        } else {
            t!("customer.new_title")
        }
        .into_owned()
    }

    /// The customers who may be the same person.
    fn warnings(&self, known: &Known<'_>) -> Vec<Warning> {
        let similar = similar_to(&self.draft, self.editing.as_ref(), known.directory.customers());
        let warning = Warning {
            title: t!("customer.similar").into_owned(),
            lines: similar.into_iter().map(similar_line).collect(),
        };
        if warning.lines.is_empty() {
            Vec::new()
        } else {
            vec![warning]
        }
    }

    /// The name, email, phone and notes with their errors.
    fn fields(&mut self, ui: &mut Ui, known: &Known<'_>, opening: u64, focus: (bool, bool)) {
        let ids = Ids::new(opening);
        let Checked { errors, taken_by, .. } = self.check(known);

        let response = common::text_line(ui, ids.name, &t!("customer.name"), &mut self.draft.name, focus);
        self.touch(Field::Name, response.changed());
        let shown = self.shows(Field::Name);
        common::error_line(ui, errors.name.as_ref().filter(|_| shown).map(name_error));

        let label = t!("customer.email");
        let response = common::text_line(ui, ids.email, &label, &mut self.draft.email, (false, false));
        self.touch(Field::Email, response.changed());
        let shown = self.shows(Field::Email);
        let email = match (taken_by, errors.email) {
            (Some(owner), _) => Some(t!("customer.email_taken", name = owner.details.name()).into_owned()),
            (None, error) => error.map(common::field_error),
        };
        common::error_line(ui, email.filter(|_| shown));

        let label = t!("customer.phone");
        let response = common::text_line(ui, ids.phone, &label, &mut self.draft.phone, (false, false));
        self.touch(Field::Phone, response.changed());
        let shown = self.shows(Field::Phone);
        common::error_line(ui, errors.phone.filter(|_| shown).map(common::field_error));

        let scroll = Id::unique(("customer_notes_scroll", opening));
        let response = common::note_field(ui, ids.notes, scroll, &t!("customer.notes"), &mut self.draft.notes);
        self.touch(Field::Notes, response.changed());
        let shown = self.shows(Field::Notes);
        common::error_line(ui, errors.notes.filter(|_| shown).map(common::field_error));
    }

    fn enter_fields(&self, opening: u64) -> Vec<Id> {
        let ids = Ids::new(opening);
        vec![ids.name, ids.email, ids.phone]
    }

    fn valid(&self, known: &Known<'_>) -> bool {
        self.outcome(known) != Outcome::Invalid
    }

    fn editing(&self) -> bool {
        self.editing.is_some()
    }

    fn save_failed(&self) -> String {
        t!("customer.save_failed").into_owned()
    }
}

impl Form {
    /// The draft checked against the customers the app knows.
    fn check<'a>(&self, known: &Known<'a>) -> Checked<'a> {
        check(&self.draft, self.editing.as_ref(), known.directory.customers())
    }

    /// What Save does now.
    fn outcome(&self, known: &Known<'_>) -> Outcome {
        outcome(&self.check(known), self.editing.as_ref())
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

impl WaitingSheet for CustomerSheet {
    fn saving(&self) -> &SaveState {
        &self.frame.saving
    }

    fn saving_mut(&mut self) -> &mut SaveState {
        &mut self.frame.saving
    }
}

/// The error text of the name.
fn name_error(error: &NameError) -> String {
    match error {
        NameError::Empty => t!("customer.error_name").into_owned(),
        NameError::TooLong { max } => common::field_error(FieldError::TooLong { max: *max }),
    }
}

/// A line of the similar-customers warning: the name and, if there are any, the phone number and the email with their
/// icons ([`contact::phone_first`]).
fn similar_line(customer: &Customer) -> WarningLine {
    let name = customer.details.name();
    let contact = contact::phone_first(&customer.details);
    if contact.shown.is_empty() {
        return WarningLine::plain(name.to_owned());
    }
    WarningLine {
        shown: format!("{name}   {}", contact.shown),
        spoken: format!("{name}, {}", contact.spoken),
    }
}
