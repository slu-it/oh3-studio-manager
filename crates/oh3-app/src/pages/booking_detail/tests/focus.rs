//! The keyboard focus stays on its control when something before it on the page comes or goes: the ids of the controls do
//! not depend on what is drawn before them.

use super::*;
use egui::Key;
use oh3_ui::store::{Failure, FailureKind};
use oh3_ui::test_support::{focused_name, press};

const NEW: &str = "Neuer Eintrag";
const LINK: &str = "Eintrag zuordnen";
const SHOW: &str = "Im Kalender zeigen";

fn shooting() -> CalendarEntry {
    entry(1, 1, "10:00", "12:00", "Shooting", None)
}

fn feier() -> CalendarEntry {
    entry(2, 2, "14:00", "15:00", "Feier", None)
}

/// What the lists hold of the booking's entries before and after the user put one in or took one out.
#[rstest]
#[case::the_first(vec![], vec![own(shooting())])]
#[case::a_second(vec![own(shooting())], vec![own(shooting()), own(feier())])]
#[case::one_of_two_gone(vec![own(shooting()), own(feier())], vec![own(shooting())])]
#[case::the_last_gone(vec![own(shooting())], vec![])]
fn the_focus_stays_on_the_buttons_after_the_chips(
    #[case] before: Vec<CalendarEntry>,
    #[case] after: Vec<CalendarEntry>,
    #[values(NEW, LINK, SHOW)] name: &str,
) {
    let (mut harness, worker) = showing(hochzeit(), before.clone(), before);
    harness.get_by_role_and_label(Role::Button, name).focus();
    harness.run();

    answer(&mut harness, &worker, after.clone(), after);

    assert_eq!(focused_name(&harness).as_deref(), Some(name));
}

#[test]
fn after_linking_an_entry_by_keyboard_enter_opens_the_list_again_and_no_sheet() {
    let (mut harness, worker) = showing(hochzeit(), vec![own(shooting()), feier()], vec![own(shooting())]);
    harness.get_by_role_and_label(Role::Button, LINK).focus();
    harness.run();
    for key in [Key::Enter, Key::Tab, Key::Enter] {
        press(&mut harness, key);
    }
    assert_eq!(
        worker.commands(),
        [StoreCommand::LinkEntry(entry_id(2), booking_id(1), TODAY)]
    );

    let linked = vec![own(shooting()), own(feier())];
    answer(&mut harness, &worker, linked.clone(), linked);

    assert_eq!(focused_name(&harness).as_deref(), Some(LINK));
    press(&mut harness, Key::Enter);
    assert!(
        has_text(&harness, "Keine freien Kalendereinträge an diesem Tag"),
        "the list is not open"
    );
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn the_open_list_stays_open_when_another_chip_comes() {
    let one = vec![own(shooting())];
    let two = vec![own(shooting()), own(entry(3, 1, "12:00", "13:00", "", None))];
    let with_feier = |own: &[CalendarEntry]| [own, &[feier()]].concat();
    let (mut harness, worker) = showing(hochzeit(), with_feier(&one), one);
    click(&mut harness, LINK);
    let row = "14:00–15:00 B: Feier";
    button(&harness, row);

    answer(&mut harness, &worker, with_feier(&two), two);

    button(&harness, "12:00–13:00 A");
    button(&harness, row);
}

/// What can come or go on the page before a control.
#[derive(Debug, Clone, Copy)]
enum Change {
    Note,
    NoPeople,
    /// The customer is no link any more.
    DeletedCustomer,
    /// The line above the day comes.
    Cancelled,
    Banner,
}

#[rstest]
fn the_focus_stays_when_something_above_comes_or_goes(
    #[values(
        Change::Note,
        Change::NoPeople,
        Change::DeletedCustomer,
        Change::Cancelled,
        Change::Banner
    )]
    change: Change,
    #[values(
        "Bearbeiten",
        "10:00–12:00 A",
        NEW,
        LINK,
        SHOW,
        "Verkleinern",
        "Vergrößern",
        "Shooting, 10:00–12:00, A, Buchung bestätigt"
    )]
    name: &str,
) {
    let entries = vec![own(shooting())];
    let (mut harness, worker) = showing(hochzeit(), entries.clone(), entries);
    harness.get_by_role_and_label(Role::Button, name).focus();
    harness.run();

    let bookings = |booking| StoreEvent::Bookings(vec![with_entry(booking, 1, 10, 12)]);
    worker.emit(match change {
        Change::Note => bookings(with_note(hochzeit(), "Nebelmaschine")),
        Change::NoPeople => bookings(booked(1, 1, FRIDAY, Confirmed, "Hochzeit", "")),
        Change::DeletedCustomer => {
            let mut people = people();
            people[0].archived = true;
            StoreEvent::Customers(people)
        }
        Change::Cancelled => bookings(booked(1, 1, FRIDAY, Cancelled, "Hochzeit", "4")),
        Change::Banner => StoreEvent::Failed(Failure::new(FailureKind::Load, "disk I/O error")),
    });
    harness.run();

    let expected = match change {
        Change::Cancelled => name.replace("bestätigt", "storniert"),
        _ => name.to_owned(),
    };
    assert_eq!(focused_name(&harness), Some(expected));
}
