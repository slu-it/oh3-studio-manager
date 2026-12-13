//! Studios: the rooms the studio rents out, in the order the user arranged them.

use uuid::Uuid;

/// The most characters a studio name may have, counted as Unicode scalar values after trimming.
pub const MAX_NAME_CHARS: usize = 100;

/// Identifies a studio: a UUID version 7, made by the app, never by the database (ADR 0011). Ids made later in the
/// same process compare greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StudioId(pub Uuid);

impl StudioId {
    /// A new, globally unique id.
    // Not `Default`: a default value that differs on every call would surprise.
    #[allow(clippy::new_without_default)]
    pub fn new() -> StudioId {
        StudioId(Uuid::now_v7())
    }
}

/// The hyphenated UUID, for logs and error messages.
impl std::fmt::Display for StudioId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// A stored studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Studio {
    pub id: StudioId,
    pub name: StudioName,
    pub color: StudioColor,
}

/// One of the eight fixed colours a studio can have (ADR 0012). No RGB values here: the app owns them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StudioColor {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    #[default]
    Blue,
    Purple,
    Pink,
}

impl StudioColor {
    /// Every colour in palette order.
    pub const ALL: [StudioColor; 8] = [
        StudioColor::Red,
        StudioColor::Orange,
        StudioColor::Yellow,
        StudioColor::Green,
        StudioColor::Teal,
        StudioColor::Blue,
        StudioColor::Purple,
        StudioColor::Pink,
    ];

    /// The lowercase English key the database stores. It must never change for a released colour.
    pub fn key(self) -> &'static str {
        match self {
            StudioColor::Red => "red",
            StudioColor::Orange => "orange",
            StudioColor::Yellow => "yellow",
            StudioColor::Green => "green",
            StudioColor::Teal => "teal",
            StudioColor::Blue => "blue",
            StudioColor::Purple => "purple",
            StudioColor::Pink => "pink",
        }
    }

    /// The colour with this exact key (case-sensitive); the inverse of [`StudioColor::key`].
    pub fn from_key(key: &str) -> Option<StudioColor> {
        StudioColor::ALL.into_iter().find(|c| c.key() == key)
    }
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
        parse_name(input, MAX_NAME_CHARS).map(StudioName)
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `input` on one line: every control character (NUL, tab, newline, …) replaced with a space, then trimmed.
pub(crate) fn single_line(input: &str) -> String {
    let spaced: String = input.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    spaced.trim().to_owned()
}

/// `input` on one line ([`single_line`]), if that is 1 to `max` characters: the rule of studio and booking type names.
pub(crate) fn parse_name(input: &str, max: usize) -> Result<String, NameError> {
    let name = single_line(input);
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().count() > max {
        return Err(NameError::TooLong { max });
    }
    Ok(name)
}

/// `order` with the item at index `from` moved so that it is at index `to` of the result; the others keep their
/// relative order. A `to` past the end moves the item to the end; a `from` past the end returns `order` unchanged.
/// Used for the ids of studios and of booking types.
pub fn moved<T: Copy>(order: &[T], from: usize, to: usize) -> Vec<T> {
    let mut result = order.to_vec();
    if from >= result.len() {
        return result;
    }
    let item = result.remove(from);
    result.insert(to.min(result.len()), item);
    result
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

    #[test]
    fn every_colour_is_found_again_by_its_key() {
        for c in StudioColor::ALL {
            assert_eq!(StudioColor::from_key(c.key()), Some(c));
        }
    }

    #[test]
    fn the_keys_are_the_palette_in_order() {
        let keys: Vec<&str> = StudioColor::ALL.iter().map(|c| c.key()).collect();

        assert_eq!(
            keys,
            ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"]
        );
    }

    #[rstest]
    #[case::capitalised("Blue")]
    #[case::empty("")]
    #[case::unknown("grey")]
    #[case::leading_space(" blue")]
    fn other_texts_are_no_colour_key(#[case] key: &str) {
        assert_eq!(StudioColor::from_key(key), None);
    }

    #[test]
    fn the_default_colour_is_blue() {
        assert_eq!(StudioColor::default(), StudioColor::Blue);
    }

    #[test]
    fn new_ids_are_uuid_version_7() {
        assert_eq!(StudioId::new().0.get_version_num(), 7);
    }

    #[test]
    fn two_new_ids_differ() {
        assert_ne!(StudioId::new(), StudioId::new());
    }

    // uuid's now_v7 guarantees "All UUIDs generated through this method by the same process are guaranteed to be
    // ordered by their creation" (a counter orders ids made in the same millisecond).
    #[test]
    fn ids_made_later_compare_greater() {
        let ids: Vec<StudioId> = (0..1000).map(|_| StudioId::new()).collect();

        assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
    }

    #[test]
    fn an_id_reads_as_the_hyphenated_uuid() {
        let id = StudioId(Uuid::from_u128(0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc));

        assert_eq!(id.to_string(), "0193b3c4-8f5e-7a3b-9c4d-123456789abc");
    }

    fn ids(ids: &[u128]) -> Vec<StudioId> {
        ids.iter().map(|&n| StudioId(Uuid::from_u128(n))).collect()
    }

    #[rstest]
    #[case::up(&[1, 2, 3, 4], 2, 0, &[3, 1, 2, 4])]
    #[case::down(&[1, 2, 3, 4], 1, 3, &[1, 3, 4, 2])]
    #[case::one_down(&[1, 2, 3, 4], 1, 2, &[1, 3, 2, 4])]
    #[case::same_place(&[1, 2, 3], 1, 1, &[1, 2, 3])]
    #[case::first_to_last(&[1, 2, 3], 0, 2, &[2, 3, 1])]
    #[case::last_to_first(&[1, 2, 3], 2, 0, &[3, 1, 2])]
    #[case::one_element(&[7], 0, 0, &[7])]
    #[case::to_beyond_the_end_is_the_end(&[1, 2, 3], 0, 9, &[2, 3, 1])]
    #[case::to_just_past_the_end_is_the_end(&[1, 2, 3], 1, 3, &[1, 3, 2])]
    #[case::from_beyond_the_end_changes_nothing(&[1, 2, 3], 3, 0, &[1, 2, 3])]
    #[case::empty(&[], 0, 0, &[])]
    fn moved_puts_the_studio_at_its_new_index(
        #[case] order: &[u128],
        #[case] from: usize,
        #[case] to: usize,
        #[case] expected: &[u128],
    ) {
        assert_eq!(moved(&ids(order), from, to), ids(expected));
    }

    #[test]
    fn moved_also_reorders_other_copy_items() {
        assert_eq!(moved(&['a', 'b', 'c'], 0, 2), ['b', 'c', 'a']);
    }

    #[rstest]
    #[case::empty(NameError::Empty, "the name is empty")]
    #[case::too_long(NameError::TooLong { max: 100 }, "the name is longer than 100 characters")]
    #[case::too_long_names_its_max(NameError::TooLong { max: 7 }, "the name is longer than 7 characters")]
    fn name_errors_read_as_english_text(#[case] error: NameError, #[case] text: &str) {
        assert_eq!(error.to_string(), text);
    }
}
