//! A booking's free-text details: title, note, the customer's name, phone and email, and the number of people.

use crate::studio::single_line;

/// The details as the booking sheet holds them: text as typed, not yet checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawDetails {
    pub title: String,
    pub note: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub people: String,
}

/// Checked details, made only by [`BookingDetails::parse`]. Every text is cleaned (see there); all may be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookingDetails {
    title: String,
    note: String,
    customer_name: String,
    customer_phone: String,
    customer_email: String,
    people: Option<u16>,
}

/// Why a field's text is not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    /// More than `max` characters after cleaning.
    TooLong { max: usize },
    /// A character other than digits, space, `+`, `-`, `/`, `(` and `)`.
    InvalidPhone,
    /// Not of the form `name@domain.tld`, or whitespace in it.
    InvalidEmail,
    /// Not a whole number from 1 to 999.
    InvalidPeople,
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

const MAX_TITLE_CHARS: usize = 100;
const MAX_NOTE_CHARS: usize = 2000;
const MAX_CUSTOMER_NAME_CHARS: usize = 100;
const MAX_PHONE_CHARS: usize = 40;
const MAX_EMAIL_CHARS: usize = 200;
const MAX_PEOPLE: u16 = 999;

impl BookingDetails {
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
    pub fn parse(raw: &RawDetails) -> Result<BookingDetails, DetailErrors> {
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
            Ok(people) if errors.is_empty() => Ok(BookingDetails {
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
impl From<&BookingDetails> for RawDetails {
    fn from(details: &BookingDetails) -> RawDetails {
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

/// The note with its line breaks as LF, every other control character a space, trimmed.
fn note_text(input: &str) -> String {
    let lines = input.replace("\r\n", "\n").replace('\r', "\n");
    let spaced: String = lines
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect();
    spaced.trim().to_owned()
}

fn too_long(text: &str, max: usize) -> Option<FieldError> {
    (text.chars().count() > max).then_some(FieldError::TooLong { max })
}

fn phone_error(phone: &str) -> Option<FieldError> {
    if let Some(error) = too_long(phone, MAX_PHONE_CHARS) {
        return Some(error);
    }
    let valid = phone.chars().all(|c| c.is_ascii_digit() || " +-/()".contains(c));
    (!valid).then_some(FieldError::InvalidPhone)
}

fn email_error(email: &str) -> Option<FieldError> {
    if let Some(error) = too_long(email, MAX_EMAIL_CHARS) {
        return Some(error);
    }
    (!email.is_empty() && !is_email(email)).then_some(FieldError::InvalidEmail)
}

/// Whether `email` is `name@domain` with a dot in the domain that is neither its first nor its last character, and
/// no whitespace anywhere.
fn is_email(email: &str) -> bool {
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((name, domain)) = email.split_once('@') else {
        return false;
    };
    let mut inner = domain.chars();
    inner.next();
    inner.next_back();
    !name.is_empty() && !domain.contains('@') && inner.as_str().contains('.')
}

/// The number of people in `text` (trimmed): none for an empty text, else ASCII digits from 1 to 999.
fn people_count(text: &str) -> Result<Option<u16>, FieldError> {
    if text.is_empty() {
        return Ok(None);
    }
    if !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(FieldError::InvalidPeople);
    }
    // All digits: parsing fails only on overflow, which is over 999 anyway.
    match text.parse::<u16>() {
        Ok(n) if (1..=MAX_PEOPLE).contains(&n) => Ok(Some(n)),
        _ => Err(FieldError::InvalidPeople),
    }
}

#[cfg(test)]
mod tests;
