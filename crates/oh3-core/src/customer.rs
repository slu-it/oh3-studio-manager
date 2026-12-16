//! Customers: who books, with the data to reach them. Never deleted, only archived (ADR 0014).

use uuid::Uuid;

use crate::studio::parse_name;
use crate::text::{MAX_NOTE_CHARS, digits, email_error, note_text, phone_error, single_line, too_long};
use crate::{FieldError, MAX_NAME_CHARS, NameError};

/// Identifies a customer: a UUID version 7 made by the app (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomerId(pub Uuid);

impl CustomerId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> CustomerId {
        CustomerId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for CustomerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// A customer's data as a form holds it: text as typed, not yet checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawCustomer {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub notes: String,
}

/// A customer's checked data, made only by [`CustomerDetails::parse`]. Every text is cleaned (see there); all but the
/// name may be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerDetails {
    name: String,
    email: String,
    phone: String,
    notes: String,
}

/// What is wrong with each field, so a form can show every problem at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CustomerErrors {
    pub name: Option<NameError>,
    pub email: Option<FieldError>,
    pub phone: Option<FieldError>,
    pub notes: Option<FieldError>,
}

impl CustomerErrors {
    /// Whether no field has an error.
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.email.is_none() && self.phone.is_none() && self.notes.is_none()
    }
}

impl CustomerDetails {
    /// Cleans and checks a form's text. Name, email and phone become one line: each control character (NUL, tab,
    /// newline, …) a space, then trimmed. The notes keep their lines: CR LF and CR become LF, other control characters
    /// a space, and the whole text is trimmed. Format characters such as U+202E (right-to-left override) are no control
    /// characters and stay. Lengths count Unicode scalar values after cleaning.
    ///
    /// # Errors
    /// [`CustomerErrors`] with an error for every field that is not valid: the name empty or over 100 characters, email
    /// over 200 or not `name@domain.tld` (one `@`, something before it, a dot after it that is neither first nor last,
    /// no whitespace), phone over 40 or with a character other than ASCII digits, space and `+ - / ( )`, notes over
    /// 2000. An empty email, phone or notes is valid.
    pub fn parse(raw: &RawCustomer) -> Result<CustomerDetails, CustomerErrors> {
        let name = parse_name(&raw.name, MAX_NAME_CHARS);
        let email = single_line(&raw.email);
        let phone = single_line(&raw.phone);
        let notes = note_text(&raw.notes);
        let field_errors = CustomerErrors {
            name: None,
            email: email_error(&email),
            phone: phone_error(&phone),
            notes: too_long(&notes, MAX_NOTE_CHARS),
        };
        match name {
            Ok(name) if field_errors.is_empty() => Ok(CustomerDetails {
                name,
                email,
                phone,
                notes,
            }),
            name => Err(CustomerErrors {
                name: name.err(),
                ..field_errors
            }),
        }
    }

    /// The name, one line, never empty.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The email address.
    pub fn email(&self) -> &str {
        &self.email
    }

    /// The phone number: digits, spaces, `+ - / ( )`.
    pub fn phone(&self) -> &str {
        &self.phone
    }

    /// The notes, several lines.
    pub fn notes(&self) -> &str {
        &self.notes
    }
}

/// The data as text again, for a form to edit.
impl From<&CustomerDetails> for RawCustomer {
    fn from(details: &CustomerDetails) -> RawCustomer {
        RawCustomer {
            name: details.name.clone(),
            email: details.email.clone(),
            phone: details.phone.clone(),
            notes: details.notes.clone(),
        }
    }
}

/// A stored customer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Customer {
    pub id: CustomerId,
    pub details: CustomerDetails,
    /// Deleted by the user: kept for the bookings and entries that name it, no longer offered or counted.
    pub archived: bool,
}

/// The customer who has `email` already, ignoring case, leaving out archived ones and `except` (the customer being
/// edited). An empty email belongs to nobody.
pub fn email_owner<'a>(email: &str, except: Option<CustomerId>, customers: &'a [Customer]) -> Option<&'a Customer> {
    if email.is_empty() {
        return None;
    }
    let email = email.to_lowercase();
    others(except, customers).find(|customer| customer.details.email.to_lowercase() == email)
}

/// The customers who may be the same person as one named `name` with the number `phone` (both cleaned as
/// [`CustomerDetails::parse`] does): the same name ignoring case, or the same digits in the phone number (a country code is
/// not resolved: "+49 170 1" and "0170 1" differ). An empty name or phone is like nobody's. Archived ones and `except`
/// (the customer being edited) are left out.
pub fn similar<'a>(
    name: &str,
    phone: &str,
    except: Option<CustomerId>,
    customers: &'a [Customer],
) -> Vec<&'a Customer> {
    let name = name.to_lowercase();
    let phone = digits(phone);
    let same_phone = |other: &Customer| !phone.is_empty() && digits(&other.details.phone) == phone;
    others(except, customers)
        .filter(|customer| customer.details.name.to_lowercase() == name || same_phone(customer))
        .collect()
}

/// The customers a new or edited one is compared with: not archived, and not `except`.
fn others(except: Option<CustomerId>, customers: &[Customer]) -> impl Iterator<Item = &Customer> {
    customers
        .iter()
        .filter(move |customer| !customer.archived && Some(customer.id) != except)
}

#[cfg(test)]
mod tests;
