//! The app's view of entry types, entries, the watch and counts, on a fake store.

use super::*;
use crate::test_support::test_harness;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::Timestamp;
use oh3_core::TypePattern;
use oh3_core::{CalendarEntry, EntryDetails, EntryId, EntryType, EntryTypeId, TimeRange, TypeName};
use oh3_ui::store::{CountOf, StoreEvent, Watch};
use oh3_ui::test_support::id;

/// The app on the Studios page: the Overview's calendar would set the watch every frame.
fn app() -> (Harness<'static, OH3App>, oh3_ui::store::FakeWorker) {
    let (store, worker) = Store::fake();
    let mut app = OH3App::with_store(store);
    app.navigation.go(oh3_core::Page::Studios);
    let mut harness = test_harness(app);
    harness.run();
    (harness, worker)
}

fn kind(n: u128, text: &str) -> EntryType {
    EntryType {
        id: EntryTypeId(uuid::Uuid::from_u128(n)),
        name: TypeName::parse(text).unwrap(),
        pattern: oh3_core::TypePattern::Plain,
        staffing: oh3_core::StaffingRole::NeedsFree,
    }
}

fn entry(n: u128) -> CalendarEntry {
    let start: Timestamp = "2026-03-30T10:00:00Z".parse().unwrap();
    CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(n)),
        studio: id(1),
        kind: None,
        time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
        link: oh3_core::EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

/// A watch of the calendar over `hours` hours of 2026-03-30.
fn watch_of(hours: i64) -> Watch {
    let start: Timestamp = "2026-03-30T00:00:00Z".parse().unwrap();
    Watch {
        calendar: TimeRange::new(start, start + jiff::SignedDuration::from_hours(hours)),
        sheet_day: None,
        booking: None,
        customer: None,
    }
}

#[test]
fn entry_types_from_the_store_replace_the_list() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "A"), kind(2, "B")]));
    harness.run();

    worker.emit(StoreEvent::EntryTypes(vec![kind(2, "B")]));
    harness.run();

    assert_eq!(harness.state().entry_types(), [kind(2, "B")]);
}

#[test]
fn entries_answering_the_current_watch_replace_the_entries() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Entries(watch_of(24), vec![entry(1)]));
    harness.run();

    worker.emit(StoreEvent::Entries(watch_of(24), vec![entry(2), entry(3)]));
    harness.run();

    assert_eq!(harness.state().entries(), [entry(2), entry(3)]);
}

#[test]
fn entries_answering_an_earlier_watch_are_dropped() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    harness.state_mut().watch(watch_of(48));
    worker.emit(StoreEvent::Entries(watch_of(48), vec![entry(1)]));
    harness.run();

    worker.emit(StoreEvent::Entries(watch_of(24), vec![entry(2)]));
    harness.run();

    assert_eq!(harness.state().entries(), [entry(1)]);
}

#[test]
fn a_changed_watch_is_sent_once_and_clears_the_entries() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(Watch::default());
    assert_eq!(worker.commands(), [], "the initial watch is already the current one");
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Entries(watch_of(24), vec![entry(1)]));
    harness.run();
    assert_eq!(harness.state().entries(), [entry(1)]);

    harness.state_mut().watch(watch_of(24));
    assert_eq!(harness.state().entries(), [entry(1)], "the same watch changes nothing");
    harness.state_mut().watch(watch_of(48));

    assert_eq!(
        worker.commands(),
        [StoreCommand::Watch(watch_of(24)), StoreCommand::Watch(watch_of(48))]
    );
    assert_eq!(
        harness.state().entries(),
        [],
        "nothing is confirmed for the new range yet"
    );
}

#[test]
fn a_change_of_only_the_sheets_day_keeps_the_entries_until_the_answer_replaces_them() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Entries(watch_of(24), vec![entry(1)]));
    harness.run();
    let with_sheet = Watch {
        sheet_day: watch_of(24).calendar,
        ..watch_of(24)
    };

    harness.state_mut().watch(with_sheet);

    assert_eq!(harness.state().entries(), [entry(1)], "the calendar went blank");
    assert_eq!(
        worker.commands(),
        [StoreCommand::Watch(watch_of(24)), StoreCommand::Watch(with_sheet)]
    );
    worker.emit(StoreEvent::Entries(with_sheet, vec![entry(1), entry(2)]));
    harness.run();
    assert_eq!(harness.state().entries(), [entry(1), entry(2)]);
}

#[test]
fn an_entry_count_from_the_store_is_kept() {
    let (mut harness, worker) = app();
    assert_eq!(harness.state().entry_count(), None);

    worker.emit(StoreEvent::EntryCount(CountOf::Studio(id(1)), 4));
    harness.run();
    worker.emit(StoreEvent::EntryCount(CountOf::Studio(id(2)), 7));
    harness.run();

    assert_eq!(harness.state().entry_count(), Some((CountOf::Studio(id(2)), 7)));
}

#[test]
fn opening_a_delete_dialog_forgets_the_last_count_until_its_own_arrives() {
    use crate::test_support::{click, click_content, harness_with};
    use oh3_ui::test_support::studio;
    let (mut harness, worker) = harness_with("de", vec![studio(1, "A")]);
    worker.emit(StoreEvent::EntryCount(CountOf::Studio(id(1)), 5));
    harness.run();
    click(&mut harness, "Studios");

    click_content(&mut harness, "A löschen");

    assert!(
        harness
            .query_by_label_contains("Kalendereinträge werden mit gelöscht")
            .is_none()
    );
    assert_eq!(worker.commands(), [StoreCommand::CountEntries(CountOf::Studio(id(1)))]);
    worker.emit(StoreEvent::EntryCount(CountOf::Studio(id(1)), 6));
    harness.run();
    harness.get_by_label("Seine 6 Kalendereinträge werden mit gelöscht.");
}

#[rstest::rstest]
#[case::studio(&["Studios"], "A löschen", "Studio löschen?", CountOf::Studio(id(1)))]
#[case::entry_type(
    &["Einstellungen", "Eintragsarten"],
    "Event löschen",
    "Eintragsart löschen?",
    CountOf::Type(oh3_ui::test_support::type_id(1))
)]
fn the_enter_that_opens_a_delete_dialog_leaves_it_open_without_an_older_count(
    #[case] page: &[&str],
    #[case] trash: &str,
    #[case] title: &str,
    #[case] of: CountOf,
) {
    use crate::test_support::click;
    use oh3_ui::test_support::{has, kind, studio};
    let (mut harness, worker) = crate::test_support::harness_with("de", vec![studio(1, "A")]);
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    worker.emit(StoreEvent::EntryCount(of, 5));
    harness.run();
    for row in page {
        click(&mut harness, row);
    }
    worker.commands();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, trash)
        .focus();
    harness.run();

    harness.key_press(egui::Key::Enter);

    let frames: Vec<_> = (0..4)
        .map(|_| {
            harness.step();
            (
                has(&harness, title),
                harness.query_by_label_contains("5 Kalendereinträge").is_some(),
            )
        })
        .collect();
    assert_eq!(frames, [(true, false); 4], "(dialog open, old count shown)");
    assert_eq!(worker.commands(), [StoreCommand::CountEntries(of)]);
}
