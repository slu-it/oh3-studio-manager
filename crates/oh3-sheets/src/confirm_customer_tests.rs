//! View tests of the dialog that deletes (archives) a customer: its three states, what it asks the worker and what it
//! sends, on a bare [`Dialogs`] with a recording `send` (the harness is in `tests.rs`).

use super::tests::{Fixture, NOW, harness};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::Customer;
use oh3_ui::test_support::{customer, customer_id, press};
use rstest::rstest;

const TITLE: &str = "Kunde löschen?";
const TEXT: &str =
    "„Anna Weber“ wird aus der Kundenliste entfernt. Bisherige Buchungen und Kalendereinträge behalten den Namen.";
const BLOCKED_TITLE: &str = "Kunde kann nicht gelöscht werden";
const CHECK_FAILED: &str = "Es konnte nicht geprüft werden, ob der Kunde noch Buchungen oder Kalendereinträge hat.";

fn anna() -> Customer {
    customer(7, "Anna Weber", "", "")
}

fn asking(locale: &str) -> Harness<'static, Fixture> {
    harness(locale, |d| d.ask_delete_customer(&anna()))
}

/// The app's answer: what customer `id` still has.
fn answer(harness: &mut Harness<'static, Fixture>, id: u128, bookings: u64, entries: u64) {
    harness.state_mut().upcoming = Some((customer_id(id), Upcoming { bookings, entries }));
    harness.run();
}

fn button<'h>(harness: &'h Harness<'static, Fixture>, label: &'h str) -> Option<egui_kittest::Node<'h>> {
    harness.query_by_role_and_label(Role::Button, label)
}

/// Whether the button `label` is there and enabled.
fn enabled(harness: &Harness<'static, Fixture>, label: &str) -> bool {
    button(harness, label).is_some_and(|node| !node.accesskit_node().is_disabled())
}

fn has(harness: &Harness<'static, Fixture>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

#[test]
fn opening_the_dialog_asks_the_worker_once_what_the_customer_has_from_today_on() {
    let mut harness = asking("de");

    harness.run();
    harness.run();

    assert_eq!(harness.state().checked, [(customer_id(7), date(2026, 12, 14))]);
}

#[test]
fn until_the_answer_the_dialog_names_the_customer_and_delete_is_disabled() {
    let harness = asking("de");

    assert!(has(&harness, TITLE) && has(&harness, TEXT), "title and text");
    assert_eq!(
        (enabled(&harness, "Löschen"), enabled(&harness, "Abbrechen")),
        (false, true)
    );
}

#[test]
fn a_customer_with_nothing_upcoming_is_archived_with_todays_date_and_now() {
    let mut harness = asking("de");
    answer(&mut harness, 7, 0, 0);
    assert!(enabled(&harness, "Löschen"), "setup");

    harness.get_by_role_and_label(Role::Button, "Löschen").click();
    harness.run();

    let now: Timestamp = NOW.parse().unwrap();
    assert_eq!(
        harness.state().sent,
        [StoreCommand::ArchiveCustomer(customer_id(7), date(2026, 12, 14), now)]
    );
    assert!(!has(&harness, TITLE), "still open");
}

#[test]
fn the_buttons_do_not_move_when_the_answer_frees_the_customer() {
    let mut harness = asking("de");
    let before = button(&harness, "Löschen").map(|node| node.rect());
    assert!(before.is_some(), "setup");

    answer(&mut harness, 7, 0, 0);

    assert_eq!(button(&harness, "Löschen").map(|node| node.rect()), before);
}

/// The space between the text `text` and the dialog's buttons.
fn gap_below(harness: &Harness<'static, Fixture>, text: &str) -> f32 {
    button(harness, "Löschen").unwrap().rect().top() - harness.get_by_label(text).rect().bottom()
}

#[test]
fn no_line_is_reserved_between_the_text_and_the_buttons_before_or_after_a_failed_check() {
    let entry = harness("de", |d| {
        d.ask_delete_entry(entry_sheet::DeleteRequest {
            id: oh3_core::EntryId(uuid::Uuid::from_u128(1)),
            label: "Shooting".to_owned(),
            date: date(2026, 12, 14),
        });
    });
    let plain = gap_below(
        &entry,
        "„Shooting“ am Montag, 14. Dezember 2026 wird endgültig gelöscht.",
    );

    let mut harness = asking("de");
    assert!((gap_below(&harness, TEXT) - plain).abs() < 0.5, "waiting");
    harness.state_mut().dialogs.check_failed();
    harness.run();

    assert!((gap_below(&harness, CHECK_FAILED) - plain).abs() < 0.5, "failed");
}

#[test]
fn cancel_and_escape_close_the_dialog_without_a_command() {
    for close in [true, false] {
        let mut harness = asking("de");
        answer(&mut harness, 7, 0, 0);

        if close {
            harness.get_by_role_and_label(Role::Button, "Abbrechen").click();
            harness.run();
        } else {
            press(&mut harness, egui::Key::Escape);
        }

        assert_eq!(
            (harness.state().sent.len(), has(&harness, TITLE)),
            (0, false),
            "button: {close}"
        );
    }
}

#[rstest]
#[case::de_one_booking("de", 1, 0, "„Anna Weber“ hat ab heute noch 1 Buchung.")]
#[case::de_entries("de", 0, 2, "„Anna Weber“ hat ab heute noch 2 Kalendereinträge.")]
#[case::de_both("de", 2, 1, "„Anna Weber“ hat ab heute noch 2 Buchungen und 1 Kalendereintrag.")]
#[case::de_one_each("de", 1, 1, "„Anna Weber“ hat ab heute noch 1 Buchung und 1 Kalendereintrag.")]
#[case::en_one_booking("en", 1, 0, "\"Anna Weber\" still has 1 booking from today on.")]
#[case::en_entries("en", 0, 2, "\"Anna Weber\" still has 2 calendar entries from today on.")]
#[case::en_both(
    "en",
    2,
    1,
    "\"Anna Weber\" still has 2 bookings and 1 calendar entry from today on."
)]
fn a_customer_with_upcoming_items_cannot_be_deleted_and_the_dialog_says_what_blocks(
    #[case] locale: &str,
    #[case] bookings: u64,
    #[case] entries: u64,
    #[case] text: &str,
) {
    let mut harness = asking(locale);

    answer(&mut harness, 7, bookings, entries);

    let title = if locale == "de" {
        BLOCKED_TITLE
    } else {
        "Customer cannot be deleted"
    };
    assert!(has(&harness, title), "title");
    assert!(has(&harness, text), "text {text}");
}

#[rstest]
#[case::the_button(0)]
#[case::escape(1)]
#[case::enter(2)]
fn the_blocked_dialog_has_only_a_close_button_which_escape_and_enter_press_too(#[case] how: u8) {
    let mut harness = asking("de");
    answer(&mut harness, 7, 1, 0);
    let buttons: Vec<String> = harness
        .query_all_by_role(Role::Button)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(buttons, ["Schließen"], "the buttons");

    match how {
        0 => {
            harness.get_by_role_and_label(Role::Button, "Schließen").click();
            harness.run();
        }
        1 => press(&mut harness, egui::Key::Escape),
        _ => press(&mut harness, egui::Key::Enter),
    }

    assert_eq!((has(&harness, BLOCKED_TITLE), harness.state().sent.len()), (false, 0));
}

#[test]
fn the_blocked_dialog_is_english_with_a_close_button() {
    let mut harness = asking("en");
    answer(&mut harness, 7, 1, 0);

    assert!(button(&harness, "Close").is_some());
}

#[test]
fn an_answer_for_another_customer_is_ignored() {
    let mut harness = asking("de");

    answer(&mut harness, 8, 3, 3);

    assert!(has(&harness, TITLE) && !has(&harness, BLOCKED_TITLE), "still waiting");
    assert!(!enabled(&harness, "Löschen"), "Delete enabled by another's answer");
}

#[test]
fn a_failed_check_says_so_instead_of_the_text_and_leaves_only_cancel_as_the_way_out() {
    let mut harness = asking("de");
    harness.state_mut().dialogs.check_failed();
    harness.run();

    assert!(has(&harness, TITLE) && has(&harness, CHECK_FAILED));
    assert!(!has(&harness, TEXT), "says that the customer will be removed");
    assert_eq!(
        (enabled(&harness, "Löschen"), enabled(&harness, "Abbrechen")),
        (false, true)
    );
    harness.get_by_role_and_label(Role::Button, "Abbrechen").click();
    harness.run();
    assert!(!has(&harness, TITLE), "Cancel closes");
}

#[test]
fn a_failed_check_is_in_english() {
    let mut harness = asking("en");

    harness.state_mut().dialogs.check_failed();
    harness.run();

    assert!(has(
        &harness,
        "Could not check whether the customer still has bookings or calendar entries."
    ));
}

#[test]
fn an_answer_that_comes_after_the_failure_decides() {
    let mut harness = asking("de");
    harness.state_mut().dialogs.check_failed();
    harness.run();

    answer(&mut harness, 7, 0, 0);

    assert!(enabled(&harness, "Löschen"));
    assert!(!has(&harness, CHECK_FAILED));
}

#[test]
fn a_failure_from_before_the_question_was_sent_is_not_the_dialogs() {
    let harness = harness("de", |d| {
        d.ask_delete_customer(&anna());
        d.check_failed();
    });

    assert!(has(&harness, TEXT), "still waiting");
    assert!(!has(&harness, CHECK_FAILED));
}

#[test]
fn a_failure_without_a_customer_dialog_changes_nothing() {
    let mut harness = harness("de", |d| d.ask_delete(&oh3_ui::test_support::studio(1, "A")));

    harness.state_mut().dialogs.check_failed();
    harness.run();

    assert!(!has(&harness, CHECK_FAILED));
}

#[test]
fn a_name_of_a_hundred_wide_characters_wraps_inside_the_dialog_and_the_buttons_stay_in_it() {
    let long = "W".repeat(100);
    let mut harness = harness("de", |d| d.ask_delete_customer(&customer(7, &long, "", "")));
    answer(&mut harness, 7, 0, 0);

    // The dialog is 400 wide in the middle of the 800 of the window; its padding is 20.
    let (left, right) = (220.0, 580.0);
    let delete = button(&harness, "Löschen").unwrap().rect();
    let cancel = button(&harness, "Abbrechen").unwrap().rect();
    let text = harness
        .query_all_by_label_contains("WWWW")
        .map(|node| node.rect())
        .next_back()
        .unwrap();
    for (name, rect) in [("text", text), ("Cancel", cancel), ("Delete", delete)] {
        assert!(
            rect.left() >= left - 0.5 && rect.right() <= right + 0.5,
            "{name} {rect:?} outside {left}..{right}"
        );
    }
    assert!(text.height() > 50.0, "{text:?} is not wrapped");
    assert!(
        text.bottom() <= delete.top(),
        "text {text:?} overlaps the buttons {delete:?}"
    );
}
