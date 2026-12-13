//! Tests of the booking details: cleaning, limits, and the phone, email and people rules.

use rstest::rstest;

use super::*;

#[derive(Debug, Clone, Copy)]
enum Field {
    Title,
    Note,
    Name,
    Phone,
    Email,
    People,
}

fn raw_with(field: Field, text: &str) -> RawDetails {
    let mut raw = RawDetails::default();
    let slot = match field {
        Field::Title => &mut raw.title,
        Field::Note => &mut raw.note,
        Field::Name => &mut raw.customer_name,
        Field::Phone => &mut raw.customer_phone,
        Field::Email => &mut raw.customer_email,
        Field::People => &mut raw.people,
    };
    *slot = text.to_owned();
    raw
}

fn text_of(details: &BookingDetails, field: Field) -> String {
    match field {
        Field::Title => details.title().to_owned(),
        Field::Note => details.note().to_owned(),
        Field::Name => details.customer_name().to_owned(),
        Field::Phone => details.customer_phone().to_owned(),
        Field::Email => details.customer_email().to_owned(),
        Field::People => details.people().map_or_default(|n| n.to_string()),
    }
}

fn error_of(errors: &DetailErrors, field: Field) -> Option<FieldError> {
    match field {
        Field::Title => errors.title,
        Field::Note => errors.note,
        Field::Name => errors.customer_name,
        Field::Phone => errors.customer_phone,
        Field::Email => errors.customer_email,
        Field::People => errors.people,
    }
}

/// The cleaned text of `field` when only that field is filled, or its error.
fn parsed(field: Field, text: &str) -> Result<String, Option<FieldError>> {
    BookingDetails::parse(&raw_with(field, text))
        .map(|details| text_of(&details, field))
        .map_err(|errors| error_of(&errors, field))
}

#[test]
fn default_details_are_empty() {
    let details = BookingDetails::default();

    assert_eq!(
        (
            details.title(),
            details.note(),
            details.customer_name(),
            details.customer_phone(),
            details.customer_email(),
            details.people()
        ),
        ("", "", "", "", "", None)
    );
}

#[test]
fn every_field_is_kept() {
    let raw = RawDetails {
        title: "Portrait".to_owned(),
        note: "Bring the green backdrop".to_owned(),
        customer_name: "Erika Mustermann".to_owned(),
        customer_phone: "+49 (30) 123-45/6".to_owned(),
        customer_email: "erika@example.de".to_owned(),
        people: "4".to_owned(),
    };

    let details = BookingDetails::parse(&raw).unwrap();

    assert_eq!(
        (
            details.title(),
            details.note(),
            details.customer_name(),
            details.customer_phone(),
            details.customer_email(),
            details.people()
        ),
        (
            "Portrait",
            "Bring the green backdrop",
            "Erika Mustermann",
            "+49 (30) 123-45/6",
            "erika@example.de",
            Some(4)
        )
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
fn one_line_fields_turn_control_characters_into_spaces_and_trim(
    #[values(Field::Title, Field::Name)] field: Field,
    #[case] input: &str,
    #[case] cleaned: &str,
) {
    assert_eq!(parsed(field, input), Ok(cleaned.to_owned()));
}

#[rstest]
#[case::phone(Field::Phone, " +49\t30 \n", "+49 30")]
#[case::email(Field::Email, "\t erika@example.de \r\n", "erika@example.de")]
#[case::people(Field::People, " \t12\n ", "12")]
fn checked_fields_are_trimmed_before_checking(#[case] field: Field, #[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(field, input), Ok(cleaned.to_owned()));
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

/// `count` characters that are valid in `field`; two bytes each where the field allows it.
fn filled(field: Field, count: usize) -> String {
    match field {
        Field::Phone => "1".repeat(count),
        Field::Email => format!("{}@b.de", "ä".repeat(count - 5)),
        _ => "ä".repeat(count),
    }
}

#[rstest]
#[case::title(Field::Title, 100)]
#[case::name(Field::Name, 100)]
#[case::note(Field::Note, 2000)]
#[case::phone(Field::Phone, 40)]
#[case::email(Field::Email, 200)]
fn fields_up_to_their_limit_are_kept(#[case] field: Field, #[case] max: usize) {
    assert_eq!(parsed(field, &filled(field, max)), Ok(filled(field, max)));
}

#[rstest]
#[case::title(Field::Title, 100)]
#[case::name(Field::Name, 100)]
#[case::note(Field::Note, 2000)]
#[case::phone(Field::Phone, 40)]
#[case::email(Field::Email, 200)]
fn fields_over_their_limit_are_too_long(#[case] field: Field, #[case] max: usize) {
    assert_eq!(
        parsed(field, &filled(field, max + 1)),
        Err(Some(FieldError::TooLong { max }))
    );
}

#[rstest]
#[case::empty("")]
#[case::digits("030123456")]
#[case::every_allowed_character("+49 (30) 123-45/6")]
fn phones_of_digits_and_separators_are_valid(#[case] phone: &str) {
    assert_eq!(parsed(Field::Phone, phone), Ok(phone.to_owned()));
}

#[rstest]
#[case::letters("abc")]
#[case::extension("030 123 x5")]
#[case::dot("030.123")]
#[case::arabic_indic_digits("\u{661}\u{662}\u{663}")]
#[case::emoji("030 📞")]
fn phones_with_other_characters_are_invalid(#[case] phone: &str) {
    assert_eq!(parsed(Field::Phone, phone), Err(Some(FieldError::InvalidPhone)));
}

#[rstest]
#[case::empty("")]
#[case::simple("a@b.de")]
#[case::dots_and_subdomains("first.last@studio.example.org")]
#[case::umlauts("jürgen@müller.de")]
fn emails_with_name_at_domain_dot_tld_are_valid(#[case] email: &str) {
    assert_eq!(parsed(Field::Email, email), Ok(email.to_owned()));
}

#[rstest]
#[case::no_at("erika.example.de")]
#[case::nothing_before_the_at("@example.de")]
#[case::no_dot_after_the_at("erika@example")]
#[case::dot_before_the_at_only("eri.ka@example")]
#[case::dot_first_after_the_at("erika@.de")]
#[case::dot_last_after_the_at("erika@example.")]
#[case::nothing_after_the_at("erika@")]
#[case::two_ats("erika@@example.de")]
#[case::two_ats_apart("erika@example@studio.de")]
#[case::space_inside("eri ka@example.de")]
#[case::tab_inside("erika@exa\tmple.de")]
#[case::no_break_space_inside("erika@exa\u{a0}mple.de")]
fn other_emails_are_invalid(#[case] email: &str) {
    assert_eq!(parsed(Field::Email, email), Err(Some(FieldError::InvalidEmail)));
}

#[rstest]
#[case::empty("", "")]
#[case::only_spaces("   ", "")]
#[case::one("1", "1")]
#[case::max("999", "999")]
#[case::leading_zeros("007", "7")]
fn people_are_1_to_999_or_none(#[case] people: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(Field::People, people), Ok(cleaned.to_owned()));
}

#[rstest]
#[case::zero("0")]
#[case::thousand("1000")]
#[case::too_big_for_u16("70000")]
#[case::negative("-1")]
#[case::fraction("1.5")]
#[case::plus_sign("+3")]
#[case::letters("abc")]
#[case::inner_space("1 2")]
#[case::arabic_indic_digit("\u{663}")]
fn other_people_counts_are_invalid(#[case] people: &str) {
    assert_eq!(parsed(Field::People, people), Err(Some(FieldError::InvalidPeople)));
}

#[test]
fn every_invalid_field_reports_its_error_at_once() {
    let raw = RawDetails {
        title: "a".repeat(101),
        note: "a".repeat(2001),
        customer_name: "a".repeat(101),
        customer_phone: "abc".to_owned(),
        customer_email: "abc".to_owned(),
        people: "0".to_owned(),
    };

    assert_eq!(
        BookingDetails::parse(&raw),
        Err(DetailErrors {
            title: Some(FieldError::TooLong { max: 100 }),
            note: Some(FieldError::TooLong { max: 2000 }),
            customer_name: Some(FieldError::TooLong { max: 100 }),
            customer_phone: Some(FieldError::InvalidPhone),
            customer_email: Some(FieldError::InvalidEmail),
            people: Some(FieldError::InvalidPeople),
        })
    );
}

#[rstest]
fn errors_are_empty_only_without_any_field_error(
    #[values(Field::Title, Field::Note, Field::Name, Field::Phone, Field::Email, Field::People)] field: Field,
) {
    let mut errors = DetailErrors::default();
    let slot = match field {
        Field::Title => &mut errors.title,
        Field::Note => &mut errors.note,
        Field::Name => &mut errors.customer_name,
        Field::Phone => &mut errors.customer_phone,
        Field::Email => &mut errors.customer_email,
        Field::People => &mut errors.people,
    };
    *slot = Some(FieldError::InvalidPeople);

    assert_eq!((DetailErrors::default().is_empty(), errors.is_empty()), (true, false));
}

#[rstest]
#[case::with_people("4", "4")]
#[case::without_people("", "")]
fn details_turn_back_into_the_cleaned_text(#[case] people: &str, #[case] text: &str) {
    let raw = RawDetails {
        title: " Portrait ".to_owned(),
        note: "line 1\r\nline 2".to_owned(),
        customer_name: "Erika".to_owned(),
        customer_phone: "030 123".to_owned(),
        customer_email: "erika@example.de".to_owned(),
        people: people.to_owned(),
    };

    let back = RawDetails::from(&BookingDetails::parse(&raw).unwrap());

    assert_eq!(
        back,
        RawDetails {
            title: "Portrait".to_owned(),
            note: "line 1\nline 2".to_owned(),
            customer_name: "Erika".to_owned(),
            customer_phone: "030 123".to_owned(),
            customer_email: "erika@example.de".to_owned(),
            people: text.to_owned(),
        }
    );
}
