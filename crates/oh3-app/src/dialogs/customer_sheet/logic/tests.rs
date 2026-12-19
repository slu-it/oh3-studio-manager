//! Tests of the customer sheet's rules.

use super::*;
use oh3_core::{FieldError, NameError};
use oh3_ui::test_support::customer;
use rstest::rstest;

fn raw(name: &str, email: &str, phone: &str) -> RawCustomer {
    RawCustomer {
        name: name.to_owned(),
        email: email.to_owned(),
        phone: phone.to_owned(),
        notes: String::new(),
    }
}

fn names(customers: &[&Customer]) -> Vec<String> {
    customers
        .iter()
        .map(|customer| customer.details.name().to_owned())
        .collect()
}

#[test]
fn a_valid_new_customer_is_sent_with_its_cleaned_data() {
    let checked = check(&raw("  Anna  ", " a@example.com ", "0170 1"), None, &[]);

    let expected = customer(1, "Anna", "a@example.com", "0170 1").details;
    assert_eq!(outcome(&checked, None), Outcome::Send(Box::new(expected)));
}

#[rstest]
#[case::no_name(raw("  ", "", ""), Some(NameError::Empty))]
#[case::a_long_name(raw(&"x".repeat(101), "", ""), Some(NameError::TooLong { max: 100 }))]
fn a_draft_with_a_wrong_field_is_invalid_and_names_it(#[case] draft: RawCustomer, #[case] name: Option<NameError>) {
    let checked = check(&draft, None, &[]);

    assert_eq!((outcome(&checked, None), checked.errors.name), (Outcome::Invalid, name));
}

#[rstest]
#[case::email(raw("Anna", "not-an-email", ""), (Some(FieldError::InvalidEmail), None, None))]
#[case::phone(raw("Anna", "", "abc"), (None, Some(FieldError::InvalidPhone), None))]
#[case::notes(RawCustomer { notes: "x".repeat(2001), ..raw("Anna", "", "") }, (None, None, Some(FieldError::TooLong { max: 2000 })))]
fn another_wrong_field_makes_it_invalid_too_and_is_the_only_one_named(
    #[case] draft: RawCustomer,
    #[case] errors: (Option<FieldError>, Option<FieldError>, Option<FieldError>),
) {
    let checked = check(&draft, None, &[]);

    assert_eq!(outcome(&checked, None), Outcome::Invalid);
    let found = checked.errors;
    assert_eq!((found.name, (found.email, found.phone, found.notes)), (None, errors));
}

#[test]
fn an_email_another_customer_has_is_taken_ignoring_case_and_makes_it_invalid() {
    let others = [customer(1, "Anna", "anna@example.com", "")];

    let checked = check(&raw("Bert", "ANNA@example.com", ""), None, &others);

    assert_eq!(checked.taken_by.map(|customer| customer.id), Some(others[0].id));
    assert_eq!(outcome(&checked, None), Outcome::Invalid);
}

#[test]
fn a_taken_email_is_found_although_another_field_is_wrong() {
    let others = [customer(1, "Anna", "anna@example.com", "")];

    let checked = check(&raw("", "anna@example.com", ""), None, &others);

    assert!(checked.taken_by.is_some());
}

#[test]
fn the_customer_being_edited_does_not_take_her_own_email() {
    let anna = customer(1, "Anna", "anna@example.com", "");
    let others = [anna.clone(), customer(2, "Bert", "", "")];

    let checked = check(&raw("Anna W.", "anna@example.com", ""), Some(&anna), &others);

    assert_eq!(checked.taken_by, None);
}

#[test]
fn customers_of_the_same_name_or_phone_are_similar_but_not_in_the_way() {
    let others = [
        customer(1, "anna", "", ""),
        customer(2, "Bert", "", "+49 170 1"),
        customer(3, "Cleo", "", "0170 1"),
    ];

    let draft = raw("Anna", "", "49 (170) 1");

    assert_eq!(names(&similar_to(&draft, None, &others)), ["anna", "Bert"]);
    assert!(matches!(outcome(&check(&draft, None, &others), None), Outcome::Send(_)));
}

#[rstest]
#[case::the_name_with_a_wrong_phone(raw("Carla Meier", "", "abc"), &["Carla Meier"])]
#[case::the_name_with_a_wrong_email(raw("Carla Meier", "bad", ""), &["Carla Meier"])]
#[case::the_phone_without_a_name(raw("", "", "0170 1"), &["Dora"])]
#[case::the_phone_with_a_name_too_long(raw(&"x".repeat(101), "", "0170 1"), &["Dora"])]
#[case::both_with_notes_too_long(RawCustomer { notes: "x".repeat(2001), ..raw("Carla Meier", "", "0170 1") }, &["Carla Meier", "Dora"])]
#[case::neither(raw(" ", "", "abc"), &[])]
fn the_name_and_the_phone_are_compared_each_when_it_is_valid_itself(
    #[case] draft: RawCustomer,
    #[case] similar: &[&str],
) {
    let others = [customer(1, "Carla Meier", "", ""), customer(2, "Dora", "", "0170 1")];

    let checked = check(&draft, None, &others);

    assert_eq!(outcome(&checked, None), Outcome::Invalid, "setup: a field is wrong");
    assert_eq!(names(&similar_to(&draft, None, &others)), similar);
}

#[rstest]
#[case::nothing_changed(raw("Anna", "", "0170 1"), &[])]
#[case::only_the_email_changed(raw("Anna", "a@example.com", "0170 1"), &[])]
#[case::the_name_changed(raw("Anne", "", "0170 1"), &["Anne", "Cleo"])]
#[case::the_phone_changed(raw("Anna", "", "0170 9"), &["Anna", "Anne"])]
#[case::the_phone_is_wrong(raw("Anna", "", "abc"), &[])]
#[case::the_phone_was_emptied(raw("Anna", "", ""), &["Anna"])]
#[case::the_name_changed_and_the_phone_is_wrong(raw("Bert", "", "abc"), &["Bert"])]
#[case::the_name_was_emptied(raw("", "", "0170 1"), &[])]
fn an_edit_is_checked_for_similar_customers_only_when_name_or_phone_changed(
    #[case] draft: RawCustomer,
    #[case] similar: &[&str],
) {
    let anna = customer(1, "Anna", "", "0170 1");
    // A second Anna and Cleo are similar to the stored values (the same name, the same phone): an edit that keeps
    // those is not checked against them.
    let customers = [
        anna.clone(),
        customer(2, "Anna", "", ""),
        customer(3, "Anne", "", "0170 9"),
        customer(4, "Bert", "", ""),
        customer(5, "Cleo", "", "0170 1"),
    ];

    assert_eq!(names(&similar_to(&draft, Some(&anna), &customers)), similar);
}

#[rstest]
#[case::the_same_text(raw("Anna", "a@example.com", "0170 1"), Outcome::Unchanged)]
#[case::only_whitespace_differs(raw("  Anna ", "a@example.com ", "0170 1"), Outcome::Unchanged)]
fn an_edit_without_a_change_closes_without_a_command(#[case] draft: RawCustomer, #[case] expected: Outcome) {
    let anna = customer(1, "Anna", "a@example.com", "0170 1");

    let all = [anna.clone()];
    let checked = check(&draft, Some(&anna), &all);

    assert_eq!(outcome(&checked, Some(&anna)), expected);
}

#[test]
fn an_edit_with_a_change_is_sent() {
    let anna = customer(1, "Anna", "", "");

    let all = [anna.clone()];
    let checked = check(&raw("Anna", "", "0170 1"), Some(&anna), &all);

    let expected = customer(1, "Anna", "", "0170 1").details;
    assert_eq!(outcome(&checked, Some(&anna)), Outcome::Send(Box::new(expected)));
}
