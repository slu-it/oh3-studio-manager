//! What the customer sheet's Save does and what it warns about: its rules without its widgets.

use oh3_core::{Customer, CustomerDetails, CustomerErrors, RawCustomer, email_owner, similar};

/// The draft checked against the customers the app knows.
#[derive(Debug)]
pub(super) struct Checked<'a> {
    /// The cleaned data, if every field is valid.
    pub(super) details: Option<CustomerDetails>,
    /// What is wrong with each field.
    pub(super) errors: CustomerErrors,
    /// The other customer who has the email already.
    pub(super) taken_by: Option<&'a Customer>,
}

/// What pressing Save (or Enter) does.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Outcome {
    /// The draft is not valid, or its email is taken; Save is disabled.
    Invalid,
    /// Editing, and nothing changed: close without a command.
    Unchanged,
    /// Save this: add a customer, or replace the one being edited.
    Send(Box<CustomerDetails>),
}

/// Checks `draft` as the data of a new customer or, with `editing`, as the edit of that customer.
pub(super) fn check<'a>(draft: &RawCustomer, editing: Option<&Customer>, customers: &'a [Customer]) -> Checked<'a> {
    let except = editing.map(|customer| customer.id);
    let (details, errors) = match CustomerDetails::parse(draft) {
        Ok(details) => (Some(details), CustomerErrors::default()),
        Err(errors) => (None, errors),
    };
    let taken_by = cleaned(&RawCustomer {
        name: ANY_NAME.to_owned(),
        email: draft.email.clone(),
        ..RawCustomer::default()
    })
    .and_then(|details| email_owner(details.email(), except, customers));
    Checked {
        details,
        errors,
        taken_by,
    }
}

/// The customers who may be the same person as the one in `draft`, a new customer or, with `editing`, the edit of that
/// one. The name and the phone count each when it is valid itself, whatever is wrong with the other fields.
pub(super) fn similar_to<'a>(
    draft: &RawCustomer,
    editing: Option<&Customer>,
    customers: &'a [Customer],
) -> Vec<&'a Customer> {
    let name = cleaned(&RawCustomer {
        name: draft.name.clone(),
        ..RawCustomer::default()
    })
    .map(|details| details.name().to_owned());
    let phone = cleaned(&RawCustomer {
        name: ANY_NAME.to_owned(),
        phone: draft.phone.clone(),
        ..RawCustomer::default()
    })
    .map(|details| details.phone().to_owned());
    // An edit that leaves name and phone as they are is not compared again: the customers it is like were there already.
    let changed = editing.is_none_or(|stored| {
        name.as_ref().is_some_and(|name| name != stored.details.name())
            || phone.as_ref().is_some_and(|phone| phone != stored.details.phone())
    });
    if !changed {
        return Vec::new();
    }
    similar(
        &name.unwrap_or_default(),
        &phone.unwrap_or_default(),
        editing.map(|customer| customer.id),
        customers,
    )
}

/// The name of a draft made to check another field by itself.
const ANY_NAME: &str = "x";

/// `raw` as it would be stored, if it is valid.
fn cleaned(raw: &RawCustomer) -> Option<CustomerDetails> {
    CustomerDetails::parse(raw).ok()
}

/// What Save does with `checked`.
pub(super) fn outcome(checked: &Checked<'_>, editing: Option<&Customer>) -> Outcome {
    let Some(details) = &checked.details else {
        return Outcome::Invalid;
    };
    if checked.taken_by.is_some() {
        return Outcome::Invalid;
    }
    if editing.is_some_and(|stored| stored.details == *details) {
        return Outcome::Unchanged;
    }
    Outcome::Send(Box::new(details.clone()))
}

#[cfg(test)]
mod tests;
