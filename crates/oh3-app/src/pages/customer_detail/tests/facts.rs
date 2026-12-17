//! The customer's data under the title: email and phone with their copy buttons, and the notes.

use super::*;
use crate::test_support::focused_name;
use egui::accesskit::Role;
use egui::output::OutputCommand;
use rstest::rstest;

/// Anna with the notes `notes`.
pub(super) fn with_notes(notes: &str) -> Vec<Customer> {
    let raw = oh3_core::RawCustomer {
        name: "Anna Weber".to_owned(),
        email: "anna@example.com".to_owned(),
        phone: "+49 30 1234".to_owned(),
        notes: notes.to_owned(),
    };
    let mut people = people();
    people[0].details = oh3_core::CustomerDetails::parse(&raw).unwrap();
    people
}

/// What the last frame asked the system to copy.
fn copied(harness: &Harness<'static, OH3App>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case::german("de", "E-Mail kopieren", "Telefon kopieren")]
#[case::english("en", "Copy email", "Copy phone")]
fn email_and_phone_stand_under_the_title_each_with_a_copy_button(
    #[case] locale: &str,
    #[case] copy_email: &str,
    #[case] copy_phone: &str,
) {
    let (harness, _worker) = page_at(locale, SIZE, 1, people(), vec![]);

    let title = harness.get_by_role(Role::Heading).rect();
    let (email, phone) = (rect(&harness, "anna@example.com"), rect(&harness, "+49 30 1234"));
    let (copy_email, copy_phone) = (button(&harness, copy_email), button(&harness, copy_phone));
    // One row, as the facts of a booking: the phone after the email's button.
    assert!(title.bottom() <= email.top(), "{title:?} {email:?}");
    assert!(copy_email.right() < phone.left(), "{copy_email:?} {phone:?}");
    assert!(
        (phone.left() - copy_email.right() - 24.0).abs() < 1.5,
        "a gap of 24 between the facts: {copy_email:?} {phone:?}"
    );
    assert!((email.center().y - phone.center().y).abs() < 1.0, "{email:?} {phone:?}");
    for (text, copy) in [(email, copy_email), (phone, copy_phone)] {
        assert!(text.right() <= copy.left(), "{text:?} {copy:?}");
        assert!(
            copy.left() - text.right() < 20.0,
            "the text is cut short: {text:?} {copy:?}"
        );
        assert!((text.center().y - copy.center().y).abs() < 1.0, "{text:?} {copy:?}");
        assert!(copy.width() >= 44.0 && copy.height() >= 44.0, "{copy:?}");
    }
}

#[rstest]
#[case::the_email("E-Mail kopieren", "anna@example.com")]
#[case::the_phone("Telefon kopieren", "+49 30 1234")]
fn a_copy_button_copies_its_text_and_not_the_other(#[case] label: &str, #[case] text: &str) {
    let (mut harness, _worker) = anna();

    harness.get_by_role_and_label(Role::Button, label).click();
    harness.step();

    assert_eq!(copied(&harness), [text]);
}

#[test]
fn a_fact_that_is_empty_has_no_text_and_no_button() {
    let (harness, _worker) = page_at("de", SIZE, 2, people(), vec![]);

    assert!(harness.query_by_label("E-Mail kopieren").is_none());
    assert!(harness.query_by_label("Telefon kopieren").is_none());
}

#[test]
fn only_the_fact_that_is_there_has_a_copy_button() {
    let mut people = people();
    people[0] = customer(1, "Anna Weber", "", "+49 30 1234");
    let (harness, _worker) = page_at("de", SIZE, 1, people, vec![]);

    assert!(harness.query_by_label("E-Mail kopieren").is_none());
    button(&harness, "Telefon kopieren");
}

/// What can come or go before the copy buttons.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// Anna gets an email.
    Email,
    /// Anna loses her email.
    NoEmail,
    Notes,
}

#[rstest]
fn the_focus_stays_on_its_button_when_a_fact_comes_or_goes(
    #[values(Change::Email, Change::NoEmail, Change::Notes)] change: Change,
    #[values("Telefon kopieren", "Bearbeiten", "Neue Buchung")] name: &str,
) {
    let mut before = people();
    if matches!(change, Change::Email) {
        before[0] = customer(1, "Anna Weber", "", "+49 30 1234");
    }
    let (mut harness, worker) = page_at("de", SIZE, 1, before, vec![]);
    harness.get_by_role_and_label(Role::Button, name).focus();
    harness.run();

    worker.emit(StoreEvent::Customers(match change {
        Change::Email => people(),
        Change::NoEmail => {
            let mut people = people();
            people[0] = customer(1, "Anna Weber", "", "+49 30 1234");
            people
        }
        Change::Notes => with_notes("Nebelmaschine"),
    }));
    harness.run();

    assert_eq!(focused_name(&harness).as_deref(), Some(name));
}

#[test]
fn without_notes_nothing_stands_for_them() {
    let (harness, _worker) = anna();

    assert_eq!(harness.query_all_by_role(Role::MultilineTextInput).count(), 0);
    assert_eq!(harness.query_all_by_label("").count(), 0);
}

#[test]
fn a_fact_that_does_not_fit_beside_the_other_goes_to_the_next_row_with_its_button() {
    let email = format!("{}@example.com", "lange.adresse".repeat(3));
    let mut people = people();
    people[0] = customer(1, "Anna Weber", &email, "+49 30 1234");
    let (harness, _worker) = page_at("de", SMALL, 1, people, vec![]);

    let (text, copy) = (rect(&harness, &email), button(&harness, "E-Mail kopieren"));
    let (phone, copy_phone) = (rect(&harness, "+49 30 1234"), button(&harness, "Telefon kopieren"));
    assert!(
        text.bottom() <= phone.top(),
        "the phone is on the next row: {text:?} {phone:?}"
    );
    assert!(
        (phone.center().y - copy_phone.center().y).abs() < 1.0,
        "{phone:?} {copy_phone:?}"
    );
    assert!(copy_phone.left() - phone.right() < 20.0, "{phone:?} {copy_phone:?}");
    assert!((text.center().y - copy.center().y).abs() < 1.0, "{text:?} {copy:?}");
}
