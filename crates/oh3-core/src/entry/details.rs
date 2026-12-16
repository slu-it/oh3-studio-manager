//! An entry's free-text details: title and note.

use crate::FieldError;
use crate::text::{MAX_NOTE_CHARS, MAX_TITLE_CHARS, note_text, single_line, too_long};

/// The details as the entry sheet holds them: text as typed, not yet checked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawDetails {
    pub title: String,
    pub note: String,
}

/// Checked details, made only by [`EntryDetails::parse`]. Both texts are cleaned (see there) and may be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryDetails {
    title: String,
    note: String,
}

/// What is wrong with each field, so the sheet can show every problem at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailErrors {
    pub title: Option<FieldError>,
    pub note: Option<FieldError>,
}

impl DetailErrors {
    /// Whether no field has an error.
    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.note.is_none()
    }
}

impl EntryDetails {
    /// Cleans and checks the sheet's text. The title becomes one line: each control character (NUL, tab, newline, …) a
    /// space, then trimmed. The note keeps its lines: CR LF and CR become LF, other control characters a space, and the
    /// whole note is trimmed. Format characters such as U+202E (right-to-left override) are no control characters and
    /// stay. Lengths count Unicode scalar values after cleaning.
    ///
    /// # Errors
    /// [`DetailErrors`] with an error for every field that is not valid: title over 100 characters, note over 2000.
    /// Empty fields are valid.
    pub fn parse(raw: &RawDetails) -> Result<EntryDetails, DetailErrors> {
        let title = single_line(&raw.title);
        let note = note_text(&raw.note);
        let errors = DetailErrors {
            title: too_long(&title, MAX_TITLE_CHARS),
            note: too_long(&note, MAX_NOTE_CHARS),
        };
        if errors.is_empty() {
            Ok(EntryDetails { title, note })
        } else {
            Err(errors)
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
}

/// The details as text again, for the sheet to edit.
impl From<&EntryDetails> for RawDetails {
    fn from(details: &EntryDetails) -> RawDetails {
        RawDetails {
            title: details.title.clone(),
            note: details.note.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
