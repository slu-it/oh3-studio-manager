//! Tests of the customer data (cleaning, limits, the email and phone rules) and of finding customers who are the same.

use rstest::rstest;

use super::*;

#[derive(Debug, Clone, Copy)]
enum Field {
    Name,
    Email,
    Phone,
    Notes,
}

/// What is wrong with one field, whatever its type.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrong {
    Name(Option<NameError>),
    Other(Option<FieldError>),
}

/// A customer named "Anna" with `text` in `field`.
fn raw_with(field: Field, text: &str) -> RawCustomer {
    let mut raw = RawCustomer {
        name: "Anna".to_owned(),
        ..RawCustomer::default()
    };
    let slot = match field {
        Field::Name => &mut raw.name,
        Field::Email => &mut raw.email,
        Field::Phone => &mut raw.phone,
        Field::Notes => &mut raw.notes,
    };
    *slot = text.to_owned();
    raw
}

/// The cleaned text of `field` when only the name and that field are filled, or its error.
fn parsed(field: Field, text: &str) -> Result<String, Wrong> {
    CustomerDetails::parse(&raw_with(field, text))
        .map(|details| {
            match field {
                Field::Name => details.name(),
                Field::Email => details.email(),
                Field::Phone => details.phone(),
                Field::Notes => details.notes(),
            }
            .to_owned()
        })
        .map_err(|errors| match field {
            Field::Name => Wrong::Name(errors.name),
            Field::Email => Wrong::Other(errors.email),
            Field::Phone => Wrong::Other(errors.phone),
            Field::Notes => Wrong::Other(errors.notes),
        })
}

#[test]
fn new_ids_are_uuid_version_7() {
    assert_eq!(CustomerId::new().0.get_version_num(), 7);
}

// uuid's now_v7 orders the ids one process makes, even in the same millisecond (see StudioId's test).
#[test]
fn ids_made_later_compare_greater() {
    let ids: Vec<CustomerId> = (0..1000).map(|_| CustomerId::new()).collect();

    assert_eq!(ids.windows(2).find(|pair| pair[0] >= pair[1]), None);
}

#[test]
fn an_id_reads_as_the_hyphenated_uuid() {
    let id = CustomerId(Uuid::from_u128(0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc));

    assert_eq!(id.to_string(), "0193b3c4-8f5e-7a3b-9c4d-123456789abc");
}

#[test]
fn every_field_is_kept() {
    let details = CustomerDetails::parse(&RawCustomer {
        name: "Erika Mustermann".to_owned(),
        email: "erika@example.de".to_owned(),
        phone: "+49 (30) 123-45/6".to_owned(),
        notes: "Prefers mornings".to_owned(),
    })
    .unwrap();

    assert_eq!(
        (details.name(), details.email(), details.phone(), details.notes()),
        (
            "Erika Mustermann",
            "erika@example.de",
            "+49 (30) 123-45/6",
            "Prefers mornings"
        )
    );
}

#[test]
fn a_customer_needs_only_a_name() {
    let details = CustomerDetails::parse(&raw_with(Field::Name, "Anna")).unwrap();

    assert_eq!(
        (details.name(), details.email(), details.phone(), details.notes()),
        ("Anna", "", "", "")
    );
}

#[rstest]
#[case::empty("")]
#[case::only_whitespace(" \t\r\n ")]
#[case::only_control_characters("\0\u{7}")]
fn a_blank_name_is_refused(#[case] name: &str) {
    assert_eq!(parsed(Field::Name, name), Err(Wrong::Name(Some(NameError::Empty))));
}

#[rstest]
#[case::surrounding_spaces("  Anna  ", "Anna")]
#[case::nul_inside("a\0b", "a b")]
#[case::tab_inside("a\tb", "a b")]
#[case::crlf_inside("a\r\nb", "a  b")]
#[case::emoji("Anna 📸", "Anna 📸")]
// U+202E (right-to-left override) is a format character, not a control character: it is kept.
#[case::rtl_override("a\u{202E}b", "a\u{202E}b")]
fn the_name_is_one_trimmed_line(#[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(Field::Name, input), Ok(cleaned.to_owned()));
}

#[rstest]
#[case::phone(Field::Phone, " +49\t30 \n", "+49 30")]
#[case::email(Field::Email, "\t erika@example.de \r\n", "erika@example.de")]
fn checked_fields_are_trimmed_before_checking(#[case] field: Field, #[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(field, input), Ok(cleaned.to_owned()));
}

#[rstest]
#[case::lines_kept("line 1\nline 2", "line 1\nline 2")]
#[case::crlf_and_cr_are_newlines("line 1\r\nline 2\rline 3", "line 1\nline 2\nline 3")]
#[case::tab_and_nul_are_spaces("a\tb\0c", "a b c")]
#[case::whole_text_trimmed("\n  line 1\n\n", "line 1")]
fn the_notes_keep_their_lines(#[case] input: &str, #[case] cleaned: &str) {
    assert_eq!(parsed(Field::Notes, input), Ok(cleaned.to_owned()));
}

/// `count` characters that are valid in `field`; two bytes each where the field allows it.
fn filled(field: Field, count: usize) -> String {
    match field {
        Field::Phone => "1".repeat(count),
        Field::Email => format!("{}@b.de", "ä".repeat(count - 5)),
        Field::Name | Field::Notes => "ä".repeat(count),
    }
}

#[rstest]
#[case::name(Field::Name, 100)]
#[case::email(Field::Email, 200)]
#[case::phone(Field::Phone, 40)]
#[case::notes(Field::Notes, 2000)]
fn fields_up_to_their_limit_are_kept(#[case] field: Field, #[case] max: usize) {
    assert_eq!(parsed(field, &filled(field, max)), Ok(filled(field, max)));
}

#[rstest]
#[case::name(Field::Name, Wrong::Name(Some(NameError::TooLong { max: 100 })), 101)]
#[case::email(Field::Email, Wrong::Other(Some(FieldError::TooLong { max: 200 })), 201)]
#[case::phone(Field::Phone, Wrong::Other(Some(FieldError::TooLong { max: 40 })), 41)]
#[case::notes(Field::Notes, Wrong::Other(Some(FieldError::TooLong { max: 2000 })), 2001)]
fn fields_over_their_limit_are_too_long(
    #[case] field: Field,
    #[case] wrong: Wrong,
    #[case] just_over: usize,
    #[values(false, true)] far_over: bool,
) {
    let count = if far_over { 10_000 } else { just_over };

    assert_eq!(parsed(field, &filled(field, count)), Err(wrong));
}

#[rstest]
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
#[case::rtl_override("030\u{202E}123")]
fn phones_with_other_characters_are_invalid(#[case] phone: &str) {
    assert_eq!(
        parsed(Field::Phone, phone),
        Err(Wrong::Other(Some(FieldError::InvalidPhone)))
    );
}

#[rstest]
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
    assert_eq!(
        parsed(Field::Email, email),
        Err(Wrong::Other(Some(FieldError::InvalidEmail)))
    );
}

#[test]
fn every_invalid_field_reports_its_error_at_once() {
    let raw = RawCustomer {
        name: " ".to_owned(),
        email: "abc".to_owned(),
        phone: "abc".to_owned(),
        notes: "a".repeat(2001),
    };

    assert_eq!(
        CustomerDetails::parse(&raw),
        Err(CustomerErrors {
            name: Some(NameError::Empty),
            email: Some(FieldError::InvalidEmail),
            phone: Some(FieldError::InvalidPhone),
            notes: Some(FieldError::TooLong { max: 2000 }),
        })
    );
}

#[rstest]
fn errors_are_empty_only_without_any_field_error(
    #[values(Field::Name, Field::Email, Field::Phone, Field::Notes)] field: Field,
) {
    let mut errors = CustomerErrors::default();
    match field {
        Field::Name => errors.name = Some(NameError::Empty),
        Field::Email => errors.email = Some(FieldError::InvalidEmail),
        Field::Phone => errors.phone = Some(FieldError::InvalidPhone),
        Field::Notes => errors.notes = Some(FieldError::TooLong { max: 1 }),
    }

    assert_eq!((CustomerErrors::default().is_empty(), errors.is_empty()), (true, false));
}

#[test]
fn details_turn_back_into_the_cleaned_text() {
    let details = details(" Erika ", "erika@example.de ", "030 123", "line 1\r\nline 2");

    assert_eq!(
        RawCustomer::from(&details),
        RawCustomer {
            name: "Erika".to_owned(),
            email: "erika@example.de".to_owned(),
            phone: "030 123".to_owned(),
            notes: "line 1\nline 2".to_owned(),
        }
    );
}

fn details(name: &str, email: &str, phone: &str, notes: &str) -> CustomerDetails {
    CustomerDetails::parse(&RawCustomer {
        name: name.to_owned(),
        email: email.to_owned(),
        phone: phone.to_owned(),
        notes: notes.to_owned(),
    })
    .unwrap()
}

fn id(n: u128) -> CustomerId {
    CustomerId(Uuid::from_u128(n))
}

fn customer(n: u128, name: &str, email: &str, phone: &str) -> Customer {
    Customer {
        id: id(n),
        details: details(name, email, phone, ""),
        archived: false,
    }
}

fn archived(n: u128, name: &str, email: &str, phone: &str) -> Customer {
    Customer {
        archived: true,
        ..customer(n, name, email, phone)
    }
}

#[rstest]
#[case::the_same("anna@example.de", None, Some(2))]
#[case::other_case("ANNA@Example.DE", None, Some(2))]
#[case::other_case_of_an_umlaut("JÜRGEN@example.de", None, Some(3))]
#[case::another_one("otto@example.de", None, None)]
#[case::only_a_part("anna@example.d", None, None)]
#[case::the_edited_customers_own("anna@example.de", Some(2), None)]
#[case::while_another_one_is_edited("anna@example.de", Some(3), Some(2))]
#[case::an_archived_customers("old@example.de", None, None)]
#[case::empty("", None, None)]
fn an_email_belongs_to_the_customer_who_has_it(
    #[case] email: &str,
    #[case] except: Option<u128>,
    #[case] owner: Option<u128>,
) {
    let customers = [
        customer(1, "Without email", "", ""),
        customer(2, "Anna", "Anna@example.de", ""),
        customer(3, "Jürgen", "jürgen@example.de", ""),
        archived(4, "Old", "old@example.de", ""),
    ];

    let found = email_owner(email, except.map(id), &customers);

    assert_eq!(found.map(|customer| customer.id), owner.map(id));
}

#[rstest]
#[case::same_name("ANNA MÜLLER", "", None, &[1])]
#[case::only_a_part_of_a_name("Anna", "", None, &[])]
#[case::same_phone_in_another_grouping("Otto", "030/12-34", None, &[2])]
#[case::name_of_one_and_phone_of_another("anna müller", "0301234", None, &[1, 2])]
#[case::only_a_part_of_a_phone("Otto", "030 12", None, &[])]
// No country-code logic.
#[case::with_the_country_code("Otto", "+49 30 1234", None, &[])]
// A phone without a digit says nothing; customer 3 has one too.
#[case::phone_of_separators("Otto", "+", None, &[])]
#[case::no_name("", "030 1234", None, &[2])]
#[case::no_name_and_no_phone("", "", None, &[])]
#[case::the_edited_customer("Anna Müller", "030 1234", Some(1), &[2])]
#[case::an_archived_customers_name_and_phone("Old", "555", None, &[])]
fn similar_customers_have_the_same_name_or_phone(
    #[case] name: &str,
    #[case] phone: &str,
    #[case] except: Option<u128>,
    #[case] expected: &[u128],
) {
    let customers = [
        customer(1, "Anna Müller", "", ""),
        customer(2, "Berta", "", "(030) 1234"),
        customer(3, "Carla", "", "-"),
        archived(4, "Old", "", "555"),
    ];

    let found = similar(name, phone, except.map(id), &customers);

    let found: Vec<u128> = found.iter().map(|customer| customer.id.0.as_u128()).collect();
    assert_eq!(found, expected);
}
