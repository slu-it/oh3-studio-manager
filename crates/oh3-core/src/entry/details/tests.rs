//! Tests of the entry details: cleaning and limits.

use rstest::rstest;

use super::*;

#[derive(Debug, Clone, Copy)]
enum Field {
    Title,
    Note,
}

fn raw_with(field: Field, text: &str) -> RawDetails {
    let mut raw = RawDetails::default();
    let slot = match field {
        Field::Title => &mut raw.title,
        Field::Note => &mut raw.note,
    };
    *slot = text.to_owned();
    raw
}

/// The cleaned text of `field` when only that field is filled, or its error.
fn parsed(field: Field, text: &str) -> Result<String, Option<FieldError>> {
    EntryDetails::parse(&raw_with(field, text))
        .map(|details| {
            match field {
                Field::Title => details.title(),
                Field::Note => details.note(),
            }
            .to_owned()
        })
        .map_err(|errors| match field {
            Field::Title => errors.title,
            Field::Note => errors.note,
        })
}

#[test]
fn default_details_are_empty() {
    let details = EntryDetails::default();

    assert_eq!((details.title(), details.note()), ("", ""));
}

#[test]
fn every_field_is_kept() {
    let raw = RawDetails {
        title: "Portrait".to_owned(),
        note: "Bring the green backdrop".to_owned(),
    };

    let details = EntryDetails::parse(&raw).unwrap();

    assert_eq!(
        (details.title(), details.note()),
        ("Portrait", "Bring the green backdrop")
    );
}

#[rstest]
#[case::surrounding_spaces("  Portrait  ", "Portrait")]
#[case::nul_inside("a\0b", "a b")]
#[case::tab_inside("a\tb", "a b")]
#[case::newline_inside("a\nb", "a b")]
#[case::crlf_inside("a\r\nb", "a  b")]
#[case::only_whitespace(" \t\n ", "")]
#[case::emoji("Shooting 📸", "Shooting 📸")]
// U+202E (right-to-left override) is a format character, not a control character: it is kept.
#[case::rtl_override("a\u{202E}b", "a\u{202E}b")]
fn the_title_turns_control_characters_into_spaces_and_is_trimmed(#[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(Field::Title, input), Ok(cleaned.to_owned()));
}

#[rstest]
#[case::lines_kept("line 1\nline 2", "line 1\nline 2")]
#[case::crlf_is_a_newline("line 1\r\nline 2", "line 1\nline 2")]
#[case::cr_is_a_newline("line 1\rline 2", "line 1\nline 2")]
#[case::tab_is_a_space("a\tb", "a b")]
#[case::nul_is_a_space("a\0b", "a b")]
#[case::whole_note_trimmed("\n  line 1\n\n", "line 1")]
#[case::inner_lines_keep_their_spaces("line 1  \n  line 2", "line 1  \n  line 2")]
#[case::only_whitespace(" \r\n\t ", "")]
fn the_note_keeps_its_lines(#[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(Field::Note, input), Ok(cleaned.to_owned()));
}

// "ä" has two bytes: the limits count characters.
#[rstest]
#[case::title(Field::Title, 100)]
#[case::note(Field::Note, 2000)]
fn fields_up_to_their_limit_are_kept(#[case] field: Field, #[case] max: usize) {
    assert_eq!(parsed(field, &"ä".repeat(max)), Ok("ä".repeat(max)));
}

#[rstest]
#[case::title(Field::Title, 100)]
#[case::note(Field::Note, 2000)]
fn fields_over_their_limit_are_too_long(#[case] field: Field, #[case] max: usize) {
    assert_eq!(
        parsed(field, &"ä".repeat(max + 1)),
        Err(Some(FieldError::TooLong { max }))
    );
}

#[test]
fn every_invalid_field_reports_its_error_at_once() {
    let raw = RawDetails {
        title: "a".repeat(101),
        note: "a".repeat(2001),
    };

    assert_eq!(
        EntryDetails::parse(&raw),
        Err(DetailErrors {
            title: Some(FieldError::TooLong { max: 100 }),
            note: Some(FieldError::TooLong { max: 2000 }),
        })
    );
}

#[rstest]
fn errors_are_empty_only_without_any_field_error(#[values(Field::Title, Field::Note)] field: Field) {
    let mut errors = DetailErrors::default();
    let slot = match field {
        Field::Title => &mut errors.title,
        Field::Note => &mut errors.note,
    };
    *slot = Some(FieldError::TooLong { max: 1 });

    assert_eq!((DetailErrors::default().is_empty(), errors.is_empty()), (true, false));
}

#[test]
fn details_turn_back_into_the_cleaned_text() {
    let raw = RawDetails {
        title: " Portrait ".to_owned(),
        note: "line 1\r\nline 2".to_owned(),
    };

    let back = RawDetails::from(&EntryDetails::parse(&raw).unwrap());

    assert_eq!(
        back,
        RawDetails {
            title: "Portrait".to_owned(),
            note: "line 1\nline 2".to_owned(),
        }
    );
}
