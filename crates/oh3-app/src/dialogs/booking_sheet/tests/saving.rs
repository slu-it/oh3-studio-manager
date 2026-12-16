//! The booking sheet while the list under it changes, while a popup is open when Save is pressed, and the English title
//! of the edit sheet.

use super::*;
use crate::dialogs::entry_sheet::tests::{has_text, point_at};
use crate::test_support::with_entry;
use rstest::rstest;

#[test]
fn the_edit_sheet_is_titled_edit_booking_in_english() {
    let summary = stored();
    let shown = summary.clone();
    let harness = sheet_of("en", vec![summary], move |dialogs, directory| {
        dialogs.open_edit_booking(&shown, TODAY, directory);
    });

    harness.get_by_role_and_label(Role::Label, "Edit booking");
    assert!(!has(&harness, "New booking"));
}

#[rstest]
#[case::dropdown(Role::ComboBox, "Status", "Bezahlt")]
#[case::month_picker(Role::Button, "Datum, Montag, 14. Dezember 2026", "Nächster Monat")]
fn a_popup_open_when_save_is_pressed_is_closed_and_takes_no_pick(
    #[case] role: Role,
    #[case] opener: &str,
    #[case] item: &str,
) {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", "Anna Weber, 0170 111");
    point_at(&mut harness, role, opener);
    assert!(has_text(&harness, item), "setup: popup open");

    harness.get_by_role_and_label(Role::Button, "Speichern").focus();
    harness.run();
    press(&mut harness, egui::Key::Space);

    assert_eq!(sent(&harness).len(), 1);
    assert!(!has_text(&harness, item), "the popup stays open over the locked sheet");
}

/// The sheet editing the stored booking, then the app's list replaced by `bookings`.
fn edit_then(bookings: Vec<BookingSummary>) -> Harness<'static, Fixture> {
    let mut harness = edit_sheet(&stored());
    harness.state_mut().directory = Directory::of(people(), bookings);
    harness.run();
    harness
}

const ONE: &str = "Der Termin der Buchung zieht mit um.";
const TWO: &str = "Die 2 Termine der Buchung ziehen mit um.";

#[test]
fn the_hint_follows_the_entries_the_booking_gets_or_loses_while_the_sheet_is_open() {
    let mut harness = edit_sheet(&stored());
    pick_day(
        &mut harness,
        "Datum, Sonntag, 20. Dezember 2026",
        "Montag, 21. Dezember 2026",
    );
    assert!(
        harness.query_by_label_contains("mit um.").is_none(),
        "setup: no entries"
    );

    let one = with_entry(stored(), 1, 8, 9);
    harness.state_mut().directory = Directory::of(people(), vec![one.clone()]);
    harness.run();
    assert!(has(&harness, ONE), "it got one");

    harness.state_mut().directory = Directory::of(people(), vec![with_entry(one, 1, 10, 11)]);
    harness.run();
    assert!(has(&harness, TWO), "it got another");

    harness.state_mut().directory = Directory::of(people(), vec![stored()]);
    harness.run();
    assert!(harness.query_by_label_contains("mit um.").is_none(), "it lost them");
}

#[test]
fn a_booking_that_disappeared_from_the_list_is_saved_like_any_other_and_a_failure_keeps_the_text() {
    let mut harness = edit_then(Vec::new());
    type_into(&mut harness, "Titel", " neu");

    click_button(&mut harness, "Speichern");

    let (save, editing, booking) = saved(&harness).expect("nothing was sent");
    assert_eq!(editing, Some(stored().booking.id));
    assert_eq!(booking.details.title(), "Hochzeit neu");
    harness
        .state_mut()
        .dialogs
        .saved(save, Err(Failure::new(FailureKind::Save, "no such booking")));
    harness.run();
    assert!(has(&harness, "Die Buchung konnte nicht gespeichert werden."));
    assert!(has(&harness, "no such booking"));
    assert_eq!(text_input(&harness, "Titel").value().as_deref(), Some("Hochzeit neu"));
    assert!(!save_is_disabled(&harness));
}
