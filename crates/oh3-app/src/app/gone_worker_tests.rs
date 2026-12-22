//! What the app says when a command cannot be queued because the storage worker has ended.

use super::*;
use crate::test_support::{click, harness_with};
use egui_kittest::kittest::Queryable;
use jiff::civil::{Date, date};
use oh3_core::{BookingInfo, BookingStatus, EntryDetails, EntryId, EntryLink, NewBooking, NewEntry, StudioColor};
use oh3_core::{PeopleWorking, TypePattern};
use oh3_ui::store::{FailureKind, SaveId, StoreEvent};
use oh3_ui::test_support::{booking_id, customer, customer_id, id, name, studio, type_fields, type_id};

const TODAY: Date = date(2026, 3, 30);
const SAVE: SaveId = SaveId(1);
const ENTRY: EntryId = EntryId(uuid::Uuid::from_u128(1));

fn entry() -> Box<NewEntry> {
    Box::new(NewEntry {
        studio: id(1),
        kind: None,
        time: oh3_core::day_range(TODAY),
        link: EntryLink::Standalone(None),
        details: EntryDetails::default(),
    })
}

fn gone() -> Failure {
    Failure::new(FailureKind::Save, "the storage worker is not running")
}

/// An app whose worker has ended, which no command told yet.
fn app() -> OH3App {
    let (store, worker) = Store::fake();
    drop(worker);
    OH3App::with_store(store)
}

#[rstest::rstest]
#[case::add_studio(StoreCommand::Add(name("A"), StudioColor::Blue))]
#[case::update_studio(StoreCommand::Update(id(1), name("A"), StudioColor::Blue))]
#[case::delete_studio(StoreCommand::Delete(id(1)))]
#[case::reorder_studios(StoreCommand::Reorder(vec![id(1)]))]
#[case::add_type(StoreCommand::AddType(type_fields("T", TypePattern::Plain, false)))]
#[case::update_type(StoreCommand::UpdateType(type_id(1), type_fields("T", TypePattern::Plain, true)))]
#[case::delete_type(StoreCommand::DeleteType(type_id(1)))]
#[case::reorder_types(StoreCommand::ReorderTypes(vec![type_id(1)]))]
#[case::set_people_working(StoreCommand::SetPeopleWorking(PeopleWorking::MIN))]
#[case::move_entry(StoreCommand::UpdateEntry(ENTRY, entry(), TODAY))]
#[case::delete_entry(StoreCommand::DeleteEntry(ENTRY))]
#[case::link_entry(StoreCommand::LinkEntry(ENTRY, booking_id(1), TODAY))]
#[case::archive_customer(StoreCommand::ArchiveCustomer(customer_id(1), TODAY, Timestamp::UNIX_EPOCH))]
#[case::archive_booking(StoreCommand::ArchiveBooking(booking_id(1), Timestamp::UNIX_EPOCH))]
fn a_change_that_cannot_be_queued_shows_in_the_banner(#[case] command: StoreCommand) {
    let mut app = app();

    assert!(!app.send(command));

    assert_eq!(app.last_error, Some(gone()));
}

#[test]
fn a_number_of_people_working_that_cannot_be_queued_is_taken_back() {
    let mut app = app();
    let [two, three] = [2, 3].map(|n| PeopleWorking::new(n).unwrap());
    let before = oh3_core::Planning {
        people: two,
        break_length: oh3_core::BreakLength::MAX,
        ..oh3_core::Planning::default()
    };
    app.planning = Some(before);

    app.set_people_working(three);

    assert_eq!(app.planning, Some(before));
    assert_eq!(app.last_error, Some(gone()));
}

// Nothing is sent, so the gone worker leaves no banner either.
#[test]
fn without_a_known_planning_a_step_of_the_people_working_sends_nothing() {
    let mut app = app();

    app.set_people_working(PeopleWorking::MAX);

    assert_eq!((app.planning, app.last_error.clone()), (None, None));
}

#[test]
fn a_break_that_cannot_be_queued_is_taken_back() {
    let mut app = app();
    let before = oh3_core::Planning {
        people: PeopleWorking::MIN,
        break_length: oh3_core::BreakLength::MAX,
        ..oh3_core::Planning::default()
    };
    app.planning = Some(before);

    app.set_break_length(oh3_core::BreakLength::MIN);

    assert_eq!(app.planning, Some(before));
    assert_eq!(app.last_error, Some(gone()));
}

// Nothing is sent, so the gone worker leaves no banner either.
#[test]
fn without_a_known_planning_a_step_of_the_break_sends_nothing() {
    let mut app = app();

    app.set_break_length(oh3_core::BreakLength::MAX);

    assert_eq!((app.planning, app.last_error.clone()), (None, None));
}

#[test]
fn a_rest_day_that_cannot_be_queued_is_taken_back() {
    let mut app = app();
    let before = oh3_core::Planning {
        rest_days: oh3_core::RestDays::NONE.with(jiff::civil::Weekday::Sunday, true),
        ..oh3_core::Planning::default()
    };
    app.planning = Some(before);

    app.set_rest_day(jiff::civil::Weekday::Monday, true);

    assert_eq!(app.planning, Some(before));
    assert_eq!(app.last_error, Some(gone()));
}

// Nothing is sent, so the gone worker leaves no banner either.
#[test]
fn without_a_known_planning_a_tick_of_a_rest_day_sends_nothing() {
    let mut app = app();

    app.set_rest_day(jiff::civil::Weekday::Monday, true);

    assert_eq!((app.planning, app.last_error.clone()), (None, None));
}

// The sheet that waits for the save shows its failure; a read changes nothing the user could think is done.
#[rstest::rstest]
#[case::save_entry(StoreCommand::SaveEntry { save: SAVE, editing: None, entry: entry(), today: TODAY })]
#[case::save_customer(StoreCommand::SaveCustomer {
    save: SAVE,
    editing: None,
    customer: Box::new(customer(1, "Anna", "", "").details),
})]
#[case::save_booking(StoreCommand::SaveBooking {
    save: SAVE,
    editing: None,
    booking: Box::new(NewBooking {
        customer: customer_id(1),
        day: TODAY,
        status: BookingStatus::Confirmed,
        paid: false,
        details: BookingInfo::default(),
    }),
    today: TODAY,
})]
#[case::watch(StoreCommand::Watch(Watch::default()))]
#[case::count(StoreCommand::CountEntries(CountOf::Studio(id(1))))]
#[case::check_customer(StoreCommand::CheckCustomer(customer_id(1), TODAY))]
fn a_save_of_a_sheet_and_a_read_that_cannot_be_queued_are_not_the_banners(#[case] command: StoreCommand) {
    let mut app = app();

    assert!(!app.send(command));

    assert_eq!(app.last_error, None);
}

#[test]
fn a_change_that_is_queued_shows_no_banner() {
    let (store, _worker) = Store::fake();
    let mut app = OH3App::with_store(store);

    assert!(app.send(StoreCommand::DeleteEntry(ENTRY)));

    assert_eq!(app.last_error, None);
}

#[test]
fn a_studio_deleted_in_the_dialog_without_a_worker_shows_one_banner() {
    let (mut harness, worker) = harness_with("de", vec![studio(1, "A")]);
    worker.emit(StoreEvent::EntryCount(CountOf::Studio(id(1)), 0));
    harness.state_mut().dialogs.ask_delete(&studio(1, "A"));
    harness.run();
    drop(worker);

    click(&mut harness, "Löschen");

    harness.get_by_label("Die Änderung konnte nicht gespeichert werden.");
    harness.get_by_label("the storage worker is not running");
}
