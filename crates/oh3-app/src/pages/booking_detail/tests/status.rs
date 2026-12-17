//! The header's status dropdown, which saves at once, and its Edit and Delete.

use super::*;
use crate::store::{Failure, FailureKind, SaveId, SavedId};
use oh3_core::BookingStatus::{Done, Editing};
use oh3_core::NewBooking;

pub(super) const BANNER: &str = "Die Änderung konnte nicht gespeichert werden.";
const SHEET: &str = "Buchung bearbeiten";

/// The booking with every text filled in.
pub(super) fn full() -> BookingSummary {
    with_note(hochzeit(), "Nebelmaschine")
}

/// The status the header shows.
pub(super) fn status(harness: &Harness<'static, OH3App>) -> String {
    harness.get_by_role(Role::ComboBox).value().unwrap_or_default()
}

/// Opens the dropdown and picks `name`.
pub(super) fn pick(harness: &mut Harness<'static, OH3App>, name: &str) {
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    click(harness, name);
}

/// The save `save` of `summary` with `status` and nothing else changed.
pub(super) fn save_of(save: u64, summary: &BookingSummary, status: BookingStatus) -> StoreCommand {
    let booking = &summary.booking;
    StoreCommand::SaveBooking {
        save: SaveId(save),
        editing: Some(booking.id),
        booking: Box::new(NewBooking {
            customer: booking.customer,
            day: booking.day,
            status,
            paid: booking.paid,
            details: booking.details.clone(),
        }),
        today: TODAY,
    }
}

/// [`full`], paid or not.
pub(super) fn full_paid(paid: bool) -> BookingSummary {
    let mut summary = full();
    summary.booking.paid = paid;
    summary
}

pub(super) fn with_status(mut summary: BookingSummary, status: BookingStatus) -> BookingSummary {
    summary.booking.status = status;
    summary
}

pub(super) fn failure() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

/// [`page_at`] with the commands so far drained.
pub(super) fn page(booking: BookingSummary) -> (Harness<'static, OH3App>, FakeWorker) {
    let (harness, worker) = page_at("de", SIZE, booking);
    worker.commands();
    (harness, worker)
}

#[test]
fn the_status_stands_beside_the_title_and_the_actions_at_the_right() {
    let (harness, _worker) = page(full());

    let title = harness.get_by_role(Role::Heading).rect();
    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let (edit, delete) = (button(&harness, "Bearbeiten"), button(&harness, "Löschen"));
    assert_eq!(status(&harness), "Bestätigt");
    assert!(
        (dropdown.left() - title.right() - 12.0).abs() < 1.0,
        "{title:?} {dropdown:?}"
    );
    assert!(
        (dropdown.center().y - title.center().y).abs() < 1.0,
        "{title:?} {dropdown:?}"
    );
    assert!(
        dropdown.right() < edit.left() && edit.right() < delete.left(),
        "{dropdown:?} {edit:?}"
    );
    assert!((delete.right() - (SIZE.x - 24.0 - 8.0)).abs() < 1.0, "{delete:?}");
    assert!(dropdown.height() >= 44.0, "{dropdown:?}");
}

/// In a narrow window Edit and Delete are in the row of the way back, so that the title has room.
#[rstest]
#[case::wide(SIZE, false, 180.0)]
// The page is 823 points wide, or one less: the window less the sidebar, the margins and the harness's.
#[case::just_wide_enough(vec2(823.0 + 280.0 + 48.0 + 16.0, 800.0), false, 180.0)]
#[case::just_too_narrow(vec2(822.0 + 280.0 + 48.0 + 16.0, 800.0), true, 180.0)]
// The status and the checkbox take 330 of the page's 456 points: the title is as wide as is left.
#[case::narrow(vec2(800.0, 500.0), true, 90.0)]
fn a_long_title_wraps_beside_the_status(#[case] size: egui::Vec2, #[case] actions_above: bool, #[case] least: f32) {
    let long = "Hochzeit von Anna und Bert mit hundert Gästen aus aller Welt im Garten hinter dem Haus";
    let (harness, _worker) = page_at("de", size, booked(1, 1, FRIDAY, Done, long, ""));

    let title = harness.get_by_role(Role::Heading).rect();
    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let (edit, back) = (button(&harness, "Bearbeiten"), button(&harness, "Zurück zu Buchungen"));
    assert!(title.height() > 60.0 && title.width() > least, "{title:?}");
    assert!(title.right() < dropdown.left(), "{title:?} {dropdown:?}");
    assert!(dropdown.right() <= size.x - 24.0 - 8.0, "{dropdown:?}");
    if actions_above {
        assert!(
            (edit.center().y - back.center().y).abs() < 1.0 && back.right() < edit.left(),
            "{edit:?} {back:?}"
        );
        assert!(title.top() >= edit.bottom(), "{title:?} {edit:?}");
    } else {
        assert!(
            dropdown.right() < edit.left() && edit.top() >= back.bottom(),
            "{edit:?} {back:?}"
        );
    }
    assert!(rect(&harness, "Anna Weber").top() >= dropdown.bottom().max(title.bottom()));
}

#[test]
fn a_title_without_a_space_leaves_the_status_and_the_actions_their_room() {
    let (harness, _worker) = page(booked(1, 1, FRIDAY, Confirmed, &"W".repeat(60), ""));

    let title = harness.get_by_role(Role::Heading).rect();
    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let edit = button(&harness, "Bearbeiten");
    assert!(title.height() > 60.0, "one line: {title:?}");
    assert!(dropdown.left() - title.right() >= 11.5, "{title:?} {dropdown:?}");
    assert!(edit.left() - dropdown.right() >= 11.5, "{dropdown:?} {edit:?}");
}

#[rstest]
fn a_status_picked_is_saved_at_once_with_nothing_else_changed_and_shown(#[values(false, true)] paid: bool) {
    let (mut harness, worker) = page(full_paid(paid));

    pick(&mut harness, "Nachbearbeitung");

    assert_eq!(worker.commands(), [save_of(1, &full_paid(paid), Editing)]);
    assert_eq!(status(&harness), "Nachbearbeitung");
    assert!(!harness.state_mut().dialogs_mut().is_open());
}

/// The table had worked out its rows for the old status.
#[test]
fn the_table_has_the_status_picked_before_the_worker_answers() {
    let row = "Bestätigt, Fr., 18.12.2026, Anna Weber, Hochzeit, 4, Noch keine Termine";
    let (mut harness, _worker) = app("de", SIZE, vec![full()]);
    click_sidebar(&mut harness, "Buchungen");
    // The bookings page's filter: confirmed alone.
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    for other in ["Angefragt", "Nachbearbeitung", "Abgeschlossen"] {
        harness.get_by_role_and_label(Role::CheckBox, other).click();
        harness.run();
    }
    crate::test_support::press(&mut harness, egui::Key::Escape);
    click(&mut harness, row);

    pick(&mut harness, "Nachbearbeitung");
    click(&mut harness, "Zurück zu Buchungen");

    assert!(has_text(&harness, "Keine Treffer"), "still found as confirmed");
}

/// The worker's lists follow one by one: first the bookings, then the day without the entry.
#[test]
fn a_booking_cancelled_here_keeps_its_entries_on_the_page() {
    let shooting = own(entry(1, 1, "10:00", "12:00", "Shooting", None));
    let (mut harness, worker) = showing(full(), vec![shooting.clone()], vec![shooting.clone()]);
    let block = "Shooting, 10:00–12:00, A, Buchung storniert";
    let shown = |harness: &Harness<'static, OH3App>| {
        button(harness, block);
        button(harness, "10:00–12:00 A");
        assert!(has_text(harness, "Storniert: Die Termine stehen nicht im Kalender."));
    };

    pick(&mut harness, "Storniert");
    shown(&harness);
    worker.emit(StoreEvent::Bookings(vec![with_entry(
        with_status(full(), Cancelled),
        1,
        10,
        12,
    )]));
    harness.run();
    shown(&harness);
    answer(&mut harness, &worker, vec![], vec![shooting]);
    shown(&harness);
}

#[test]
fn the_status_it_has_picked_again_sends_nothing() {
    let (mut harness, worker) = page(full());

    pick(&mut harness, "Bestätigt");

    assert_eq!(worker.commands(), []);
}

#[test]
fn a_refused_status_shows_in_the_banner_and_the_old_one_again_also_without_a_list() {
    let (mut harness, worker) = page(full());
    pick(&mut harness, "Nachbearbeitung");

    worker.emit(StoreEvent::Saved(SaveId(1), Err(failure())));
    harness.run();

    assert_eq!(status(&harness), "Bestätigt");
    assert!(has_text(&harness, BANNER));
    assert!(has_text(&harness, "database is locked"));
}

#[test]
fn a_saved_status_stays_until_its_list_comes_and_shows_no_banner() {
    let (mut harness, worker) = page(full());
    pick(&mut harness, "Nachbearbeitung");

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(booking_id(1)))));
    harness.run();

    assert_eq!(status(&harness), "Nachbearbeitung");
    assert!(!has_text(&harness, BANNER));
    // Confirmed: what the list says next counts.
    worker.emit(StoreEvent::Bookings(vec![with_status(full(), Done)]));
    harness.run();
    assert_eq!(status(&harness), "Abgeschlossen");
}

/// The second status is picked before the worker has answered the first.
#[rstest]
#[case::both_saved(true, true, "Abgeschlossen")]
#[case::the_second_refused(true, false, "Nachbearbeitung")]
#[case::the_first_refused(false, true, "Abgeschlossen")]
#[case::both_refused(false, false, "Bestätigt")]
fn of_two_quick_changes_the_last_one_saved_shows(#[case] first: bool, #[case] second: bool, #[case] expected: &str) {
    let (mut harness, worker) = page(full());
    let answer = |save, saved: bool| {
        let result = if saved {
            Ok(SavedId::Booking(booking_id(1)))
        } else {
            Err(failure())
        };
        StoreEvent::Saved(SaveId(save), result)
    };
    pick(&mut harness, "Nachbearbeitung");
    pick(&mut harness, "Abgeschlossen");
    let sent = [save_of(1, &full(), Editing), save_of(2, &full(), Done)];
    assert_eq!(worker.commands(), sent);

    worker.emit(answer(1, first));
    if first {
        worker.emit(StoreEvent::Bookings(vec![with_status(full(), Editing)]));
    }
    harness.run();
    assert_eq!(
        status(&harness),
        "Abgeschlossen",
        "the one picked last, still to be answered"
    );
    // No list follows: its read fails.
    worker.emit(answer(2, second));
    harness.run();

    assert_eq!(status(&harness), expected);
}

#[test]
fn a_gone_worker_takes_the_status_back() {
    let (mut harness, worker) = page(full());
    drop(worker);

    pick(&mut harness, "Nachbearbeitung");

    assert_eq!(status(&harness), "Bestätigt");
    assert!(has_text(&harness, BANNER));
}

#[test]
fn a_worker_that_ends_before_its_answer_takes_the_status_back() {
    let (mut harness, worker) = page(full());
    pick(&mut harness, "Nachbearbeitung");
    assert_eq!(status(&harness), "Nachbearbeitung", "setup");

    drop(worker);
    // Only the frame the app asks for by itself while it waits sees it.
    let wait = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(wait <= std::time::Duration::from_secs(1), "{wait:?}");
    harness.run();

    assert_eq!(status(&harness), "Bestätigt");
    assert!(has_text(&harness, BANNER));
}

const DELETED: &str = "Dieser Kunde ist gelöscht. Bitte einen anderen wählen.";

#[test]
fn a_cancelled_booking_of_a_deleted_customer_opens_its_sheet_with_the_status_and_the_error() {
    let (mut harness, worker) = page(booked(1, 3, FRIDAY, Cancelled, "Hochzeit", ""));

    pick(&mut harness, "Nachbearbeitung");

    assert!(has_text(&harness, SHEET) && has_text(&harness, DELETED));
    let field = harness.get_by_role_and_label(Role::ComboBox, "Status").value();
    assert_eq!(field.as_deref(), Some("Nachbearbeitung"));
    let saves = worker.commands();
    assert!(
        !saves
            .iter()
            .any(|command| matches!(command, StoreCommand::SaveBooking { .. })),
        "{saves:?}"
    );
    click(&mut harness, "Abbrechen");
    assert_eq!(status(&harness), "Storniert");
}

#[rstest]
#[case::active_with_them_already(FRIDAY, Confirmed, "Nachbearbeitung", Editing)]
#[case::of_the_past(date(2026, 12, 15), Cancelled, "Nachbearbeitung", Editing)]
#[case::cancelled_now(FRIDAY, Confirmed, "Storniert", Cancelled)]
fn other_changes_of_a_booking_of_a_deleted_customer_are_saved(
    #[case] day: Date,
    #[case] before: BookingStatus,
    #[case] name: &str,
    #[case] after: BookingStatus,
) {
    let booking = booked(1, 3, day, before, "Hochzeit", "");
    let (mut harness, worker) = page(booking.clone());

    pick(&mut harness, name);

    assert_eq!(worker.commands(), [save_of(1, &booking, after)]);
}

#[test]
fn a_click_beside_the_open_dropdown_only_closes_it() {
    let (mut harness, _worker) = page(full());
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    assert!(
        harness.query_by_role_and_label(Role::Button, "Storniert").is_some(),
        "setup"
    );

    let beside = egui::pos2(SIZE.x - 60.0, BOTTOM - 40.0);
    crate::test_support::drag(&mut harness, beside, beside);

    assert!(harness.query_by_role_and_label(Role::Button, "Storniert").is_none());
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

/// The list opens over the facts and the entries, beside which it leaves room. It stands further right beside a longer `title`.
#[rstest]
#[case::the_customer("Anna Weber", "Hochzeit")]
#[case::an_entry("09:00–10:00 A", "Hochzeit")]
#[case::a_new_entry("Neuer Termin", "Hochzeit im Garten hinter dem Haus")]
#[case::the_calendar("Im Kalender zeigen", "Hochzeit")]
fn a_click_beside_the_open_dropdown_is_none_on_what_is_under_the_header(#[case] label: &str, #[case] title: &str) {
    let booking = booked(1, 1, FRIDAY, Confirmed, title, "");
    let (mut harness, _worker) = showing(booking, vec![], vec![own(entry(1, 1, "09:00", "10:00", "", None))]);
    let node = |harness: &Harness<'static, OH3App>| harness.query_by_label(label).map(|node| node.rect().center());
    let at = node(&harness).unwrap();
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    let list = button(&harness, "Storniert");
    assert!(
        !list.expand(20.0).x_range().contains(at.x),
        "setup: {list:?} covers {at:?}"
    );
    let shown = |harness: &mut Harness<'static, OH3App>| {
        let dialog = harness.state_mut().dialogs_mut().is_open();
        (heading(harness), dialog)
    };

    crate::test_support::drag(&mut harness, at, at);
    assert!(harness.query_by_role_and_label(Role::Button, "Storniert").is_none());
    assert_eq!(shown(&mut harness), (title.to_owned(), false));

    // The next one is.
    crate::test_support::drag(&mut harness, at, at);
    assert_ne!(shown(&mut harness), (title.to_owned(), false));
}

#[test]
fn edit_opens_the_bookings_sheet() {
    let (mut harness, _worker) = page(full());

    click(&mut harness, "Bearbeiten");

    assert!(has_text(&harness, SHEET));
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").value();
    assert_eq!(title.as_deref(), Some("Hochzeit"));
}

#[test]
fn delete_asks_and_then_archives_the_booking_and_the_table_opens_with_the_next_list() {
    let (mut harness, worker) = page(with_entry(full(), 1, 10, 12));

    click(&mut harness, "Löschen");

    assert!(has_text(
        &harness,
        "Die Buchung von Anna Weber am Freitag, 18. Dezember 2026 wird gelöscht."
    ));
    assert!(has_text(&harness, "1 Termin verschwindet aus dem Kalender."));
    assert_eq!(worker.commands(), []);
    let confirm = harness
        .get_all_by_role_and_label(Role::Button, "Löschen")
        .last()
        .unwrap();
    confirm.click();
    harness.run();
    assert_eq!(worker.commands(), [StoreCommand::ArchiveBooking(booking_id(1), noon())]);
    assert_eq!(heading(&harness), "Hochzeit", "still in the list");
    worker.emit(StoreEvent::Bookings(Vec::new()));
    harness.run();
    assert_eq!(heading(&harness), "Buchungen");
}

/// The worker could not read a list after a save: the app keeps what it had.
fn load_failed() -> StoreEvent {
    StoreEvent::Failed(Failure::new(FailureKind::Load, "disk I/O error"))
}

/// Replaces the text of the open sheet's field `label` with `text`.
fn retype(harness: &mut Harness<'static, OH3App>, role: Role, label: &str, text: &str) {
    harness.get_by_role_and_label(role, label).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
}

/// The saves of bookings among the commands sent since.
fn saves(worker: &FakeWorker) -> Vec<StoreCommand> {
    let sent = worker.commands().into_iter();
    sent.filter(|command| matches!(command, StoreCommand::SaveBooking { .. }))
        .collect()
}

const NOTE: Role = Role::MultilineTextInput;

#[rstest]
fn a_status_picked_after_an_edit_keeps_the_edit_also_when_the_list_could_not_be_read(
    #[values(false, true)] paid: bool,
) {
    let (mut harness, worker) = page(full_paid(paid));
    click(&mut harness, "Bearbeiten");
    retype(&mut harness, NOTE, "Notiz", "Ohne Nebel");
    click(&mut harness, "Datum, Freitag, 18. Dezember 2026");
    click(&mut harness, "Samstag, 19. Dezember 2026");
    click(&mut harness, "Speichern");
    let mut edited = with_note(full_paid(paid), "Ohne Nebel");
    edited.booking.day = date(2026, 12, 19);
    assert_eq!(saves(&worker), [save_of(1, &edited, Confirmed)], "setup");

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(booking_id(1)))));
    worker.emit(load_failed());
    harness.run();
    assert!(has_text(&harness, "Ohne Nebel") && has_text(&harness, "Samstag, 19. Dezember 2026"));
    pick(&mut harness, "Nachbearbeitung");

    assert_eq!(saves(&worker), [save_of(2, &edited, Editing)]);
}

/// The worker answers in the order of the saves, so the status is answered before the edit that was made after it.
#[rstest]
#[case::saved(true)]
#[case::refused(false)]
fn an_edit_made_while_a_status_waits_is_kept_with_the_status_the_sheet_had(#[case] status_saved: bool) {
    let (mut harness, worker) = page(full());
    pick(&mut harness, "Nachbearbeitung");
    click(&mut harness, "Bearbeiten");
    retype(&mut harness, NOTE, "Notiz", "Ohne Nebel");
    click(&mut harness, "Speichern");
    let edited = with_status(with_note(full(), "Ohne Nebel"), Editing);
    assert_eq!(
        saves(&worker),
        [save_of(1, &full(), Editing), save_of(2, &edited, Editing)],
        "setup"
    );

    let saved = || Ok(SavedId::Booking(booking_id(1)));
    let first = if status_saved { saved() } else { Err(failure()) };
    for event in [
        StoreEvent::Saved(SaveId(1), first),
        load_failed(),
        StoreEvent::Saved(SaveId(2), saved()),
        load_failed(),
    ] {
        worker.emit(event);
        harness.run();
    }

    assert_eq!(status(&harness), "Nachbearbeitung");
    pick(&mut harness, "Abgeschlossen");
    assert_eq!(saves(&worker), [save_of(3, &edited, Done)]);
}

#[test]
fn the_table_finds_a_booking_by_what_was_saved_before_the_list_comes() {
    let (mut harness, worker) = app("de", SIZE, vec![with_entry(full(), 1, 10, 12)]);
    click_sidebar(&mut harness, "Buchungen");
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("Gala");
    harness.run();
    assert!(has_text(&harness, "Keine Treffer"), "setup");
    harness.state_mut().go(Page::Booking(booking_id(1)));
    harness.run();
    click(&mut harness, "Bearbeiten");
    retype(&mut harness, Role::TextInput, "Titel", "Gala");
    click(&mut harness, "Speichern");

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(booking_id(1)))));
    worker.emit(load_failed());
    harness.run();
    click(&mut harness, "Zurück zu Buchungen");

    // With the entries the list had.
    button(
        &harness,
        "Bestätigt, Fr., 18.12.2026, Anna Weber, Gala, 4, A 10:00–12:00",
    );
}
