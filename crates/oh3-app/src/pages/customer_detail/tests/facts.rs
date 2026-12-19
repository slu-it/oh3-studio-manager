//! The customer's data under the title: email and phone with their copy buttons, and the notes.

use super::*;
use egui::accesskit::Role;
use egui::output::OutputCommand;
use egui_phosphor::regular::{ENVELOPE_SIMPLE, PHONE};
use oh3_ui::style::BODY;
use oh3_ui::test_support::focused_name;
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
    let (email_name, phone_name) = if locale == "de" {
        ("E-Mail", "Telefon")
    } else {
        ("Email", "Phone")
    };
    let (email, phone) = (
        rect(&harness, &format!("{email_name} anna@example.com")),
        rect(&harness, &format!("{phone_name} +49 30 1234")),
    );
    let (copy_email, copy_phone) = (button(&harness, copy_email), button(&harness, copy_phone));
    // One row, as the facts of a booking: the phone after the email's button.
    assert!(title.bottom() <= email.top(), "{title:?} {email:?}");
    // The second fact starts with its icon.
    let phone_icon = painted(&harness, PHONE).0;
    assert!(copy_email.right() < phone_icon.left(), "{copy_email:?} {phone_icon:?}");
    assert!(
        (phone_icon.left() - copy_email.right() - 24.0).abs() < 1.5,
        "a gap of 24 between the facts: {copy_email:?} {phone_icon:?}"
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
    #[values("Telefon kopieren", "Bearbeiten", "Neue Buchung", "Buchungen (0)")] name: &str,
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
fn a_short_note_is_as_tall_as_its_lines() {
    let (harness, _worker) = page_at("de", SIZE, 1, with_notes("Nebelmaschine\nund Torte"), vec![]);

    let note = rect(&harness, "Nebelmaschine\nund Torte");
    assert!(note.top() >= rect(&harness, "Telefon +49 30 1234").bottom(), "{note:?}");
    assert!((2.0 * BODY..3.0 * BODY).contains(&note.height()), "{note:?}");
    // What follows the note is as far down as its two lines make it, not as the five lines of the tallest note.
    let tab = |harness: &Harness<'static, OH3App>| {
        harness
            .get_by_role_and_label(Role::Button, "Buchungen (0)")
            .rect()
            .top()
    };
    let one = tab(&page_at("de", SIZE, 1, with_notes("1"), vec![]).0);
    let gain = tab(&harness) - one;
    assert!((BODY..1.5 * BODY).contains(&gain), "two lines are {gain} below one");
}

#[test]
fn of_a_long_note_five_lines_show_and_the_rest_scrolls() {
    let tab = |harness: &Harness<'static, OH3App>| {
        harness
            .get_by_role_and_label(Role::Button, "Buchungen (0)")
            .rect()
            .top()
    };
    let five = tab(&page_at("de", SIZE, 1, with_notes("1\n2\n3\n4\n5"), vec![]).0);
    let one = tab(&page_at("de", SIZE, 1, with_notes("1"), vec![]).0);
    let row = (five - one) / 4.0;
    assert!(
        (BODY..1.5 * BODY).contains(&row),
        "five lines are {five} down, one {one}"
    );
    let lines: Vec<String> = (1..=12).map(|n| format!("Zeile {n}")).collect();
    let note = lines.join("\n");
    let (mut harness, _worker) = page_at("de", SIZE, 1, with_notes(&note), vec![]);
    assert!((tab(&harness) - five).abs() < 1.0, "{} {five}", tab(&harness));

    let text = rect(&harness, &note);
    wheel(&mut harness, egui::pos2(text.left() + 20.0, text.top() + 30.0), 60.0);

    let moved = text.top() - rect(&harness, &note).top();
    assert!((moved - 60.0).abs() < 1.0, "scrolled by {moved}");
}

#[test]
fn without_notes_nothing_stands_for_them() {
    let (harness, _worker) = anna();

    assert_eq!(harness.query_all_by_role(Role::MultilineTextInput).count(), 0);
    assert_eq!(harness.query_all_by_label("").count(), 0);
}

#[test]
fn a_long_email_is_cut_before_its_copy_button_which_stays_in_the_page() {
    let email = format!("{}@example.com", "sehr.lange.adresse".repeat(5));
    let mut people = people();
    people[0] = customer(1, "Anna Weber", &email, "+49 30 1234");
    let (harness, _worker) = page_at("de", SMALL, 1, people, vec![]);

    let text = rect(&harness, &format!("E-Mail {email}"));
    let copy = button(&harness, "E-Mail kopieren");
    assert!(text.right() <= copy.left(), "{text:?} {copy:?}");
    assert!(
        copy.left() - text.right() < 20.0,
        "the text is cut short: {text:?} {copy:?}"
    );
    assert!(
        (copy.right() - (SMALL.x - 34.0 - egui::style::ScrollStyle::solid().bar_width - 2.0)).abs() <= 1.5,
        "the button is at the page's right edge: {copy:?}"
    );
    let cut = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .any(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.elided && text.galley.text() == email));
    assert!(cut, "the email is not cut");
}

#[test]
fn a_fact_that_does_not_fit_beside_the_other_goes_to_the_next_row_with_its_button() {
    let email = format!("{}@example.com", "lange.adresse".repeat(3));
    let mut people = people();
    people[0] = customer(1, "Anna Weber", &email, "+49 30 1234");
    let (harness, _worker) = page_at("de", SMALL, 1, people, vec![]);

    let (text, copy) = (
        rect(&harness, &format!("E-Mail {email}")),
        button(&harness, "E-Mail kopieren"),
    );
    let (phone, copy_phone) = (
        rect(&harness, "Telefon +49 30 1234"),
        button(&harness, "Telefon kopieren"),
    );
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

/// Where the text `text` was painted in the last frame, and its colour.
fn painted(harness: &Harness<'static, OH3App>, text: &str) -> (Rect, egui::Color32) {
    let found: Vec<_> = oh3_ui::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some((
                shape.galley.rect.translate(shape.pos.to_vec2()),
                // `layout_no_wrap` puts the colour into the layout job; `painter.galley` passes it only as the fallback.
                match shape.galley.job.sections[0].format.color {
                    egui::Color32::PLACEHOLDER => shape.fallback_color,
                    color => color,
                },
            )),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{text:?} painted {found:?}");
    found[0]
}

#[rstest]
#[case::the_email(ENVELOPE_SIMPLE, "E-Mail anna@example.com")]
#[case::the_phone(PHONE, "Telefon +49 30 1234")]
fn each_fact_has_its_icon_in_the_weak_colour_before_its_value_in_the_same_row(#[case] icon: &str, #[case] label: &str) {
    let (harness, _worker) = anna();

    let (glyph, color) = painted(&harness, icon);
    let value = rect(&harness, label);
    assert!(glyph.right() <= value.left(), "{glyph:?} {value:?}");
    assert!(value.left() - glyph.right() < 20.0, "{glyph:?} {value:?}");
    assert!((glyph.center().y - value.center().y).abs() < 2.0, "{glyph:?} {value:?}");
    assert_eq!(color, harness.ctx.global_style().visuals.weak_text_color());
    assert!(
        harness.query_by_label_contains(icon).is_none(),
        "a screen reader would read the icon"
    );
}
