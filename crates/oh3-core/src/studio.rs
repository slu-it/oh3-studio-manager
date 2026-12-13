//! Studios: the rooms the studio rents out, in the order the user arranged them.

/// The most characters a studio name may have, counted as Unicode scalar values after trimming.
pub const MAX_NAME_CHARS: usize = 100;

/// Identifies a stored studio (its SQLite rowid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StudioId(pub i64);

/// A stored studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Studio {
    pub id: StudioId,
    pub name: StudioName,
}

/// A valid studio name: trimmed, 1 to [`MAX_NAME_CHARS`] characters, no control characters. Several studios may share
/// a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioName(String);

/// Why a text is no valid studio name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    /// Nothing but whitespace.
    Empty,
    /// More than `max` characters after trimming.
    TooLong { max: usize },
}

/// Technical English, for logs and error chains; the UI shows its own translated text.
impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("the name is empty"),
            Self::TooLong { max } => write!(f, "the name is longer than {max} characters"),
        }
    }
}

impl StudioName {
    /// Replaces every control character (NUL, tab, newline, …) with a space, trims, and checks the result is a valid
    /// studio name. So a pasted `"Studio\nA"` becomes `"Studio A"`, and a name never contains a control character.
    ///
    /// # Errors
    /// [`NameError::Empty`] for an input of only whitespace and control characters, [`NameError::TooLong`] for more
    /// than [`MAX_NAME_CHARS`] characters after trimming.
    pub fn parse(input: &str) -> Result<StudioName, NameError> {
        let spaced: String = input.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let name = spaced.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(NameError::TooLong { max: MAX_NAME_CHARS });
        }
        Ok(StudioName(name.to_owned()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::empty("")]
    #[case::only_spaces("   ")]
    #[case::only_tabs_and_newlines("\t\n ")]
    #[case::only_nul("\0")]
    #[case::only_control_chars("\0\u{7}\u{1b}")]
    fn blank_names_are_empty(#[case] input: &str) {
        assert_eq!(StudioName::parse(input), Err(NameError::Empty));
    }

    #[rstest]
    #[case::surrounding_spaces("  Studio A  ", "Studio A")]
    #[case::tabs_and_newlines("\tStudio A\n", "Studio A")]
    #[case::inner_spaces_kept("Studio  A", "Studio  A")]
    fn names_are_trimmed(#[case] input: &str, #[case] stored: &str) {
        assert_eq!(
            StudioName::parse(input).map(|n| n.as_str().to_owned()),
            Ok(stored.to_owned())
        );
    }

    // Each control character becomes one space before trimming, so a name never contains one (SQLite's length()
    // stops at a NUL, so the CHECK on the table would count such a name wrong).
    #[rstest]
    #[case::tab_inside("Studio\tA", "Studio A")]
    #[case::newline_inside("Studio\nA", "Studio A")]
    #[case::crlf_inside("Studio\r\nA", "Studio  A")]
    #[case::leading_nul("\0x", "x")]
    #[case::nul_and_bell_inside("a\0b\u{7}c", "a b c")]
    #[case::escape_inside("a\u{1b}b", "a b")]
    fn control_characters_become_spaces(#[case] input: &str, #[case] stored: &str) {
        assert_eq!(
            StudioName::parse(input).map(|n| n.as_str().to_owned()),
            Ok(stored.to_owned())
        );
    }

    #[rstest]
    #[case::ascii("a".repeat(MAX_NAME_CHARS + 1))]
    #[case::two_byte_chars("ä".repeat(MAX_NAME_CHARS + 1))]
    fn names_over_the_limit_are_too_long(#[case] input: String) {
        assert_eq!(
            StudioName::parse(&input),
            Err(NameError::TooLong { max: MAX_NAME_CHARS })
        );
    }

    #[rstest]
    #[case::ascii("a".repeat(MAX_NAME_CHARS), "a".repeat(MAX_NAME_CHARS))]
    // 200 bytes: the limit counts characters, not bytes.
    #[case::two_byte_chars("ä".repeat(MAX_NAME_CHARS), "ä".repeat(MAX_NAME_CHARS))]
    // The surrounding spaces are trimmed before counting.
    #[case::surrounding_spaces(format!("  {}  ", "a".repeat(MAX_NAME_CHARS)), "a".repeat(MAX_NAME_CHARS))]
    // A trailing NUL becomes a space and is trimmed before counting.
    #[case::trailing_nul(format!("{}\0", "a".repeat(MAX_NAME_CHARS)), "a".repeat(MAX_NAME_CHARS))]
    fn names_at_the_limit_are_accepted(#[case] input: String, #[case] stored: String) {
        assert_eq!(StudioName::parse(&input).map(|n| n.as_str().to_owned()), Ok(stored));
    }

    #[rstest]
    #[case::empty(NameError::Empty, "the name is empty")]
    #[case::too_long(NameError::TooLong { max: 100 }, "the name is longer than 100 characters")]
    #[case::too_long_names_its_max(NameError::TooLong { max: 7 }, "the name is longer than 7 characters")]
    fn name_errors_read_as_english_text(#[case] error: NameError, #[case] text: &str) {
        assert_eq!(error.to_string(), text);
    }
}
