//! An entry's free-text details: title, note, the customer's name, phone and email, and the number of people.

use crate::FieldError;
use crate::text::{
    MAX_NOTE_CHARS, MAX_TITLE_CHARS, email_error, note_text, people_count, phone_error, single_line, too_long,
};

/// The details as the entry sheet holds them: text as typed, not yet checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawDetails {
    pub title: String,
    pub note: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub people: String,
}

/// Checked details, made only by [`EntryDetails::parse`]. Every text is cleaned (see there); all may be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryDetails {
    title: String,
    note: String,
    customer_name: String,
    customer_phone: String,
    customer_email: String,
    people: Option<u16>,
}

/// What is wrong with each field, so the sheet can show every problem at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailErrors {
    pub title: Option<FieldError>,
    pub note: Option<FieldError>,
    pub customer_name: Option<FieldError>,
    pub customer_phone: Option<FieldError>,
    pub customer_email: Option<FieldError>,
    pub people: Option<FieldError>,
}

impl DetailErrors {
    /// Whether no field has an error.
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.note.is_none()
            && self.customer_name.is_none()
            && self.customer_phone.is_none()
            && self.customer_email.is_none()
            && self.people.is_none()
    }
}

const MAX_CUSTOMER_NAME_CHARS: usize = 100;

impl EntryDetails {
    /// Cleans and checks the sheet's text. Every field but the note becomes one line: each control character (NUL,
    /// tab, newline, …) a space, then trimmed. The note keeps its lines: CR LF and CR become LF, other control
    /// characters a space, and the whole note is trimmed. Format characters such as U+202E (right-to-left override)
    /// are no control characters and stay. Lengths count Unicode scalar values after cleaning.
    ///
    /// # Errors
    /// [`DetailErrors`] with an error for every field that is not valid: title and customer name over 100
    /// characters, note over 2000, phone over 40 or with a character other than ASCII digits, space and `+ - / ( )`,
    /// email over 200 or not `name@domain.tld` (one `@`, something before it, a dot after it that is neither first
    /// nor last, no whitespace), people not a number of ASCII digits from 1 to 999. Empty fields are valid.
    pub fn parse(raw: &RawDetails) -> Result<EntryDetails, DetailErrors> {
        let title = single_line(&raw.title);
        let note = note_text(&raw.note);
        let customer_name = single_line(&raw.customer_name);
        let customer_phone = single_line(&raw.customer_phone);
        let customer_email = single_line(&raw.customer_email);
        let people = people_count(raw.people.trim());
        let errors = DetailErrors {
            title: too_long(&title, MAX_TITLE_CHARS),
            note: too_long(&note, MAX_NOTE_CHARS),
            customer_name: too_long(&customer_name, MAX_CUSTOMER_NAME_CHARS),
            customer_phone: phone_error(&customer_phone),
            customer_email: email_error(&customer_email),
            people: people.err(),
        };
        match people {
            Ok(people) if errors.is_empty() => Ok(EntryDetails {
                title,
                note,
                customer_name,
                customer_phone,
                customer_email,
                people,
            }),
            _ => Err(errors),
        }
    }

    /// The title, one line.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The note, several lines.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// The customer's name, one line.
    pub fn customer_name(&self) -> &str {
        &self.customer_name
    }

    /// The customer's phone number: digits, spaces, `+ - / ( )`.
    pub fn customer_phone(&self) -> &str {
        &self.customer_phone
    }

    /// The customer's email address.
    pub fn customer_email(&self) -> &str {
        &self.customer_email
    }

    /// How many people come, 1 to 999, if known.
    pub fn people(&self) -> Option<u16> {
        self.people
    }
}

/// The details as text again, for the sheet to edit: no people is an empty text.
impl From<&EntryDetails> for RawDetails {
    fn from(details: &EntryDetails) -> RawDetails {
        RawDetails {
            title: details.title.clone(),
            note: details.note.clone(),
            customer_name: details.customer_name.clone(),
            customer_phone: details.customer_phone.clone(),
            customer_email: details.customer_email.clone(),
            people: details.people.map_or_default(|n| n.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
