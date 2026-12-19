//! The header's paid checkbox, which saves at once like the status, and the quick saves of both together.

use super::status::{BANNER, failure, full, full_paid, page, pick, save_of, status};
use super::*;
use oh3_core::BookingStatus::Editing;
use oh3_core::NewBooking;
use oh3_ui::store::{SaveId, SavedId};

const PAID: &str = "Bezahlt";

/// Whether the header's checkbox is ticked.
fn ticked(harness: &Harness<'static, OH3App>) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, PAID)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// Clicks the header's checkbox and runs the frames that follow.
fn tick(harness: &mut Harness<'static, OH3App>) {
    harness.get_by_role_and_label(Role::CheckBox, PAID).click();
    harness.run();
}

/// The save `save` of `summary` with `status` and `paid` and nothing else changed.
fn save_with(save: u64, summary: &BookingSummary, status: BookingStatus, paid: bool) -> StoreCommand {
    let booking = &summary.booking;
    StoreCommand::SaveBooking {
        save: SaveId(save),
        editing: Some(booking.id),
        booking: Box::new(NewBooking {
            customer: booking.customer,
            day: booking.day,
            status,
            paid,
            details: booking.details.clone(),
        }),
        today: TODAY,
    }
}

fn saved(save: u64) -> StoreEvent {
    StoreEvent::Saved(SaveId(save), Ok(SavedId::Booking(booking_id(1))))
}

fn refused(save: u64) -> StoreEvent {
    StoreEvent::Saved(SaveId(save), Err(failure()))
}

#[test]
fn the_checkbox_stands_right_after_the_status_in_the_row_of_the_title() {
    let (harness, _worker) = page(full());

    let title = harness.get_by_role(Role::Heading).rect();
    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, PAID).rect();
    let edit = button(&harness, "Bearbeiten");
    assert!(
        (checkbox.left() - dropdown.right() - 12.0).abs() < 1.0,
        "{dropdown:?} {checkbox:?}"
    );
    assert!(
        (checkbox.center().y - dropdown.center().y).abs() < 1.0 && (checkbox.center().y - title.center().y).abs() < 1.0,
        "{title:?} {dropdown:?} {checkbox:?}"
    );
    assert!(checkbox.right() < edit.left(), "{checkbox:?} {edit:?}");
    assert!(checkbox.height() >= 44.0, "{checkbox:?}");
    assert!(!ticked(&harness));
}

#[test]
fn the_checkbox_shows_the_stored_flag_and_is_english_in_english() {
    let (harness, _worker) = page(full_paid(true));
    assert!(ticked(&harness));

    let (harness, _worker) = page_at("en", SIZE, full());
    harness.get_by_role_and_label(Role::CheckBox, "Paid");
}

/// In a window narrower than the one row, Edit and Delete move up and the checkbox goes under the status, so that the
/// title keeps its room.
#[test]
fn below_one_row_the_checkbox_is_under_the_status_and_the_actions_are_up() {
    let size = vec2(800.0, 500.0);
    let (harness, _worker) = page_at("de", size, full());

    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, PAID).rect();
    let (edit, back) = (button(&harness, "Bearbeiten"), button(&harness, "Zurück zu Buchungen"));
    assert!(
        (checkbox.left() - dropdown.left()).abs() < 0.5,
        "{dropdown:?} {checkbox:?}"
    );
    assert!(checkbox.top() >= dropdown.bottom(), "{dropdown:?} {checkbox:?}");
    assert!((edit.center().y - back.center().y).abs() < 1.0, "{edit:?} {back:?}");
    // The room kept for it is the whole checkbox: it is not squeezed.
    let (wide, _worker) = page(full());
    let whole = wide.get_by_role_and_label(Role::CheckBox, PAID).rect().width();
    assert!((checkbox.width() - whole).abs() < 0.5, "{checkbox:?} against {whole}");
}

/// The focus stays with the checkbox by its id when the window crosses the width of one row.
#[test]
fn the_focus_stays_on_the_checkbox_when_the_layout_changes() {
    let (mut harness, _worker) = page(full());
    harness.get_by_role_and_label(Role::CheckBox, PAID).focus();
    harness.run();

    harness.set_size(vec2(800.0, 500.0));
    harness.run_steps(8);

    assert_eq!(oh3_ui::test_support::focused_name(&harness).as_deref(), Some(PAID));
    assert!(
        harness.get_by_role_and_label(Role::CheckBox, PAID).rect().top()
            >= harness.get_by_role(Role::ComboBox).rect().bottom()
    );
}

/// The table and the other pages read the directory: the edit sheet takes the booking from it.
fn paid_in_the_sheet(harness: &mut Harness<'static, OH3App>) -> bool {
    click(harness, "Bearbeiten");
    let boxes = harness.get_all_by_role_and_label(Role::CheckBox, PAID);
    let sheet = boxes.last().unwrap();
    sheet.accesskit_node().toggled() == Some(Toggled::True)
}

#[rstest]
fn a_click_saves_at_once_with_only_paid_changed_and_shows_in_the_page_and_the_directory(
    #[values(false, true)] before: bool,
) {
    let (mut harness, worker) = page(full_paid(before));

    tick(&mut harness);

    assert_eq!(worker.commands(), [save_with(1, &full(), Confirmed, !before)]);
    assert_eq!(ticked(&harness), !before);
    assert_eq!(paid_in_the_sheet(&mut harness), !before);
}

#[test]
fn a_refused_paid_shows_in_the_banner_and_is_taken_back_also_without_a_list() {
    let (mut harness, worker) = page(full());
    tick(&mut harness);

    worker.emit(refused(1));
    harness.run();

    assert!(!ticked(&harness));
    assert!(has_text(&harness, BANNER));
    assert!(has_text(&harness, "database is locked"));
    assert!(!paid_in_the_sheet(&mut harness));
}

#[test]
fn a_saved_paid_stays_until_its_list_comes_and_shows_no_banner() {
    let (mut harness, worker) = page(full());
    tick(&mut harness);

    worker.emit(saved(1));
    harness.run();

    assert!(ticked(&harness));
    assert!(!has_text(&harness, BANNER));
    worker.emit(StoreEvent::Bookings(vec![full_paid(false)]));
    harness.run();
    assert!(!ticked(&harness), "what the list says next counts");
}

/// The second change is made before the worker has answered the first.
#[rstest]
#[case::both_saved(true, true, false)]
#[case::the_second_refused(true, false, true)]
#[case::the_first_refused(false, true, false)]
#[case::both_refused(false, false, false)]
fn of_two_quick_paid_changes_the_last_one_saved_shows(
    #[case] first: bool,
    #[case] second: bool,
    #[case] expected: bool,
) {
    let (mut harness, worker) = page(full());
    let answer = |save, ok| if ok { saved(save) } else { refused(save) };
    tick(&mut harness);
    tick(&mut harness);
    let sent = [
        save_with(1, &full(), Confirmed, true),
        save_with(2, &full(), Confirmed, false),
    ];
    assert_eq!(worker.commands(), sent);

    worker.emit(answer(1, first));
    if first {
        worker.emit(StoreEvent::Bookings(vec![full_paid(true)]));
    }
    harness.run();
    assert!(!ticked(&harness), "the one made last, still to be answered");
    worker.emit(answer(2, second));
    harness.run();

    assert_eq!(ticked(&harness), expected);
}

/// The status is picked, then paid; the status save fails.
#[test]
fn a_refused_status_goes_back_but_the_paid_ticked_after_it_stays_and_the_second_save_carried_the_status() {
    let (mut harness, worker) = page(full());
    pick(&mut harness, "Nachbearbeitung");
    tick(&mut harness);
    let sent = [save_of(1, &full(), Editing), save_with(2, &full(), Editing, true)];
    assert_eq!(worker.commands(), sent);

    worker.emit(refused(1));
    harness.run();

    assert_eq!(status(&harness), "Bestätigt");
    assert!(ticked(&harness));
    assert!(has_text(&harness, BANNER));
}

/// Paid is ticked, then the status picked; the paid save fails: only what it changed goes back.
#[test]
fn a_refused_paid_goes_back_but_the_status_picked_after_it_stays() {
    let (mut harness, worker) = page(full());
    tick(&mut harness);
    pick(&mut harness, "Nachbearbeitung");
    let sent = [
        save_with(1, &full(), Confirmed, true),
        save_with(2, &full(), Editing, true),
    ];
    assert_eq!(worker.commands(), sent);

    worker.emit(refused(1));
    harness.run();

    assert!(!ticked(&harness));
    assert_eq!(status(&harness), "Nachbearbeitung");
}

/// The list that comes was read before the picks: every pick shows again, the last one of a field winning.
#[test]
fn a_list_that_comes_shows_every_waiting_pick_again_in_the_order_they_were_sent() {
    let (mut harness, worker) = page(full());
    tick(&mut harness);
    pick(&mut harness, "Nachbearbeitung");
    tick(&mut harness);
    worker.commands();

    worker.emit(StoreEvent::Bookings(vec![full_paid(true)]));
    harness.run();

    assert_eq!(status(&harness), "Nachbearbeitung");
    assert!(!ticked(&harness), "the second pick of paid, not the first");
}

#[test]
fn a_gone_worker_takes_the_paid_back() {
    let (mut harness, worker) = page(full());
    drop(worker);

    tick(&mut harness);

    assert!(!ticked(&harness));
    assert!(has_text(&harness, BANNER));
}

#[test]
fn a_paid_change_of_an_upcoming_booking_of_a_deleted_customer_is_sent_and_not_refused() {
    let booking = booked(1, 3, FRIDAY, Confirmed, "Hochzeit", "");
    let (mut harness, worker) = page(booking.clone());

    tick(&mut harness);

    assert_eq!(worker.commands(), [save_with(1, &booking, Confirmed, true)]);
    assert!(!harness.state_mut().dialogs_mut().is_open());
    assert!(ticked(&harness));
}

/// A title of one long word takes all the room it is left: the checkbox and the actions keep theirs.
#[test]
fn a_title_without_a_space_leaves_the_checkbox_its_room_in_one_row() {
    let (harness, _worker) = page(booked(1, 1, FRIDAY, Confirmed, &"W".repeat(60), ""));

    let title = harness.get_by_role(Role::Heading).rect();
    let dropdown = harness.get_by_role(Role::ComboBox).rect();
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, PAID).rect();
    let edit = button(&harness, "Bearbeiten");
    assert!(title.height() > 60.0, "one line: {title:?}");
    // The gaps are the spacing between widgets, twice between the checkbox and Edit: the left part's room ends one after it.
    assert!(
        (dropdown.left() - title.right() - 12.0).abs() < 0.5,
        "{title:?} {dropdown:?}"
    );
    assert!(
        (edit.left() - checkbox.right() - 24.0).abs() < 0.5,
        "{checkbox:?} {edit:?}"
    );
}
