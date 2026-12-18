//! View tests of the button beside the entry sheet's booking that opens it: when it is there and enabled, and what it does.

use rstest::rstest;

use super::super::tests::{Fixture, harness_with};
use super::booking_tests::*;
use super::flow_tests::{is_open, sent};
use super::tests::*;
use super::*;
use crate::app::directory::Directory;
use crate::style::MIN_TOUCH;
use crate::test_support::click_button;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::BookingId;

const OPEN: &str = "Zur Buchung";
const SAVE_FIRST: &str = "Erst speichern oder abbrechen";

/// Whether the button that opens the booking is there and enabled (`None`: not there), and whether the hint says why not.
fn open_button(harness: &Harness<'static, Fixture>) -> (Option<bool>, bool) {
    let button = harness.query_by_role_and_label(Role::Button, OPEN);
    let enabled = button.map(|button| !button.accesskit_node().is_disabled());
    (enabled, has_text(harness, SAVE_FIRST))
}

#[rstest]
#[case::a_new_entry(new(EntryLink::Standalone(None)), None)]
#[case::a_new_entry_of_a_booking(new(in_booking(5)), None)]
#[case::a_stored_one_on_its_own(edit(own(1)), None)]
#[case::a_stored_one_of_a_booking(edit(in_booking(5)), Some(true))]
#[case::of_a_booking_not_known(edit(in_booking(99)), Some(false))]
fn only_a_stored_entry_of_a_booking_has_a_button_that_opens_it(
    #[case] harness: Harness<'static, Fixture>,
    #[case] expected: Option<bool>,
) {
    assert_eq!(open_button(&harness), (expected, false));
}

#[test]
fn a_booking_picked_for_an_entry_on_its_own_brings_no_button() {
    let mut harness = edit(own(1));

    pick(&mut harness, "Buchung", ANNAS);

    assert_eq!(open_button(&harness), (None, false));
}

#[test]
fn the_button_stands_beside_the_field_at_the_end_of_the_row() {
    let mut harness = edit(in_booking(5));
    let row = harness.get_by_role_and_label(Role::TextInput, "Titel").rect();
    let rects = |harness: &Harness<'static, Fixture>| {
        (
            harness.get_by_role_and_label(Role::ComboBox, "Buchung").rect(),
            harness.get_by_role_and_label(Role::Button, OPEN).rect(),
        )
    };
    let (field, button) = rects(&harness);

    assert_eq!((field.y_range(), field.height()), (button.y_range(), MIN_TOUCH));
    assert_eq!((field.left(), button.right()), (row.left(), row.right()));
    assert_eq!(button.left() - field.right(), 12.0);

    // The hint takes no room of its own: nothing moves under the fingers that type.
    type_into(&mut harness, "Titel", " neu");
    let hint = harness.get_by_role_and_label(Role::Label, SAVE_FIRST).rect();
    assert_eq!(rects(&harness), (field, button));
    assert!(
        (hint.right() - row.right()).abs() < 1.0 && hint.bottom() <= button.top(),
        "{hint:?} not over {button:?}"
    );
}

#[test]
fn opening_the_booking_closes_the_sheet_and_hands_on_which_without_a_command() {
    let mut harness = edit(in_booking(6));

    click_button(&mut harness, OPEN);

    assert_eq!((sent(&harness), is_open(&harness)), (Vec::new(), false));
    let dialogs = &mut harness.state_mut().dialogs;
    assert_eq!(
        dialogs.take_booking_to_open(),
        Some(BookingId(uuid::Uuid::from_u128(6)))
    );
    assert_eq!(dialogs.take_booking_to_open(), None, "handed on twice");
}

#[rstest]
#[case::typed_text(|harness: &mut Harness<'static, Fixture>| type_into(harness, "Titel", " neu"))]
#[case::another_booking(|harness: &mut Harness<'static, Fixture>| pick(harness, "Buchung", WEDDING))]
#[case::no_booking(|harness: &mut Harness<'static, Fixture>| pick(harness, "Buchung", "Ohne Buchung"))]
fn with_unsaved_changes_the_button_is_disabled_and_the_hint_says_why(
    #[case] change: fn(&mut Harness<'static, Fixture>),
) {
    let mut harness = edit(in_booking(5));

    change(&mut harness);

    assert_eq!(open_button(&harness), (Some(false), true));
}

#[test]
fn the_button_is_enabled_again_once_the_change_is_taken_back() {
    let mut harness = edit(in_booking(5));
    pick(&mut harness, "Buchung", WEDDING);

    pick(&mut harness, "Buchung", ANNAS);

    assert_eq!(open_button(&harness), (Some(true), false));
}

#[test]
fn the_button_and_its_hint_are_english_too() {
    let mut harness = sheet("en", |dialogs| dialogs.open_edit_entry(&stored(in_booking(5))));
    type_into(&mut harness, "Title", " new");

    let button = harness.get_by_role_and_label(Role::Button, "Open booking");
    assert!(button.accesskit_node().is_disabled());
    assert!(has_text(&harness, "Save or cancel first"));
}

#[test]
fn text_typed_in_the_frame_of_the_click_is_not_lost() {
    let mut harness = edit(in_booking(5));
    text_field(&harness, "Titel").focus();
    harness.run();
    // A screen reader's click leaves the focus, and so the text, in the title; a pointer's press ends it a frame before.
    let (target_node, target_tree) = {
        let button = harness.get_by_role_and_label(Role::Button, OPEN);
        button.accesskit_node().locate()
    };
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_tree,
        target_node,
        data: None,
    });
    let events = [egui::Event::Text("x".to_owned()), click];
    harness.input_mut().events.extend(events);
    harness.step();
    harness.run();

    let title = harness.query_by_role_and_label(Role::TextInput, "Titel");
    let title = title.and_then(|field| field.value());
    assert_eq!(title.as_deref(), Some("Shootingx"), "the sheet closed");
    assert_eq!(harness.state_mut().dialogs.take_booking_to_open(), None);
}

#[rstest]
#[case::the_dropdown(Role::ComboBox, "Buchung")]
#[case::the_button(Role::Button, OPEN)]
fn in_a_short_window_the_focus_brings_the_field_into_view(#[case] role: Role, #[case] label: &str) {
    let entry = stored(in_booking(5));
    let mut harness = harness_with(
        "de",
        egui::vec2(800.0, 330.0),
        |dialogs| dialogs.open_edit_entry(&entry),
        |fixture| {
            confirm(fixture, Vec::new());
            fixture.directory = Directory::of(customers(), bookings());
        },
    );
    // From the note at the end of the fields, where the booking is scrolled out of view.
    harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").focus();
    harness.run_steps(8);
    let heading = harness
        .get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten")
        .rect()
        .bottom();
    let top = |harness: &Harness<'static, Fixture>| harness.get_by_role_and_label(role, label).rect().top();
    assert!(top(&harness) < heading, "setup: in view already");

    harness.get_by_role_and_label(role, label).focus();
    harness.run_steps(8);

    assert!(top(&harness) >= heading, "{} above {heading}", top(&harness));
}

// Under the booking comes the customer, or, of an entry in a booking, which has no customer field, the note.
#[rstest]
#[case::without_the_button(own(1), "Kunde")]
#[case::with_the_button(in_booking(5), "Notiz")]
fn the_next_field_follows_the_booking_at_the_distance_of_any_two_fields(#[case] link: EntryLink, #[case] next: &str) {
    let harness = edit(link);
    let gap = |above: &str, below: &str| {
        let above = harness.get_by_role_and_label(Role::ComboBox, above).rect();
        harness.get_by_role_and_label(Role::Label, below).rect().top() - above.bottom()
    };

    assert_eq!(gap("Buchung", next), gap("Beginn", "Buchung"));
}
