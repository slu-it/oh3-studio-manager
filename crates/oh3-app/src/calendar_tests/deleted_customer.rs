//! What the app says when a deleted customer would get something upcoming, with a real database: today is Wednesday 16 December 2026.

use super::entry_sheet::{answer, week_watch};
use super::*;
use crate::app::OH3App;
use crate::startup::Startup;
use crate::test_support::{content_buttons, week_settings};
use oh3_core::{CustomerId, EntryLink, Language, NewBooking, NewEntry, StudioName};
use oh3_storage::Database;
use oh3_ui::settings::BackupSettings;
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent};
use oh3_ui::test_support::{customer, drag, press_and_move};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const BANNER: &str = "Die Änderung konnte nicht gespeichert werden.";

fn wednesday() -> Timestamp {
    "2026-12-16T10:30:00Z".parse().unwrap()
}

/// Runs the app until `done` holds, a frame after each event of the worker.
fn until(
    harness: &mut Harness<'static, OH3App>,
    events: &Receiver<()>,
    done: impl Fn(&Harness<'static, OH3App>) -> bool,
) {
    harness.run();
    while !done(harness) {
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("the worker has nothing more to say");
        harness.run();
    }
}

/// Whether the one block named `label` is in the column headed `header`.
fn block_in(harness: &Harness<'static, OH3App>, label: &str, header: &str) -> bool {
    let blocks = content_buttons(harness, label);
    let column = rect_of(harness, Role::Label, header);
    blocks.len() == 1 && column.x_range().contains(blocks[0].rect().center().x)
}

const SENTENCE: &str = "Anna ist gelöscht. Neue oder künftige Kalendereinträge sind für diesen Kunden nicht möglich.";

/// A database in `dir` with studio A, and Anna, whose id comes back with it.
fn with_anna(dir: &tempfile::TempDir) -> (Database, oh3_core::StudioId, CustomerId) {
    let db = Database::open_in(dir.path()).unwrap();
    let studio = db
        .add_studio(&StudioName::parse("A").unwrap(), StudioColor::Blue)
        .unwrap();
    let anna = db.add_customer(&customer(1, "Anna", "", "").details).unwrap();
    (db, studio.id, anna.id)
}

/// The values of "Shooting" in `studio` on `day` from 10:00 to 12:00 with `link`.
fn shooting(studio: oh3_core::StudioId, day: Date, link: EntryLink) -> NewEntry {
    let entry = entry(1, 1, day, "10:00", "12:00", "Shooting", None);
    NewEntry {
        studio,
        kind: None,
        time: entry.time,
        link,
        details: entry.details,
    }
}

/// The app on `db` on Wednesday, the Overview in the Week mode, and a signal after each event of the worker.
fn app_on(db: Database) -> (Harness<'static, OH3App>, Receiver<()>) {
    rust_i18n::set_locale("de");
    let (notify, events) = channel();
    let app = OH3App::new(
        Startup::Ready(db),
        week_settings(),
        BackupSettings::default(),
        None,
        Language::German,
        move || {
            // The test may have ended.
            let _ = notify.send(());
        },
    )
    .with_clock(wednesday);
    let harness = Harness::builder()
        .with_size(vec2(1200.0, 800.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    (harness, events)
}

// Her only entry was on Monday, so she could be deleted on Wednesday.
#[rstest::rstest]
#[case::to_friday("Fr 18.12.", true)]
#[case::to_tuesday("Di 15.12.", false)]
fn a_past_entry_of_a_deleted_customer_dragged_into_the_future_stays_with_the_banner(
    #[case] header: &str,
    #[case] refused: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (db, studio, anna) = with_anna(&dir);
    let today = oh3_core::local(wednesday()).0;
    let own = EntryLink::Standalone(Some(anna));
    db.add_entry(&shooting(studio, TODAY, own), today).unwrap();
    db.archive_customer(anna, today, wednesday()).unwrap();
    let (mut harness, events) = app_on(db);
    let label = "Shooting, 10:00–12:00, A";
    until(&mut harness, &events, |harness| block_in(harness, label, "Mo 14.12."));
    let (from, to) = (point(&harness, "Mo 14.12.", "10:40"), point(&harness, header, "10:40"));

    drag(&mut harness, from, to);

    if refused {
        until(&mut harness, &events, |harness| {
            harness.query_by_label(BANNER).is_some() && block_in(harness, label, "Mo 14.12.")
        });
        harness.get_by_label(SENTENCE);
    } else {
        until(&mut harness, &events, |harness| block_in(harness, label, header));
        drop(harness);
        let stored = Database::open_in(dir.path())
            .unwrap()
            .entries_of_customer(anna)
            .unwrap();
        assert_eq!(oh3_core::local(stored[0].time.start()).0, date(2026, 12, 15));
    }
}

/// The app in `locale` on Wednesday with a fake worker, in the Week mode, and an entry of the deleted Anna on `day` from 10:00
/// to 12:00 in studio A; the commands so far are drained.
fn with_entry_of_anna(locale: &str, day: Date) -> (Harness<'static, OH3App>, FakeWorker, CalendarEntry) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(wednesday)
        .with_settings(week_settings(), Language::German);
    let mut harness = Harness::builder()
        .with_size(vec2(1200.0, 800.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    let mut anna = customer(1, "Anna", "", "");
    anna.archived = true;
    let own = CalendarEntry {
        link: EntryLink::Standalone(Some(anna.id)),
        ..entry(1, 1, day, "10:00", "12:00", "Shooting", None)
    };
    worker.emit(StoreEvent::Studios(vec![coloured(1, "A", StudioColor::Blue)]));
    worker.emit(StoreEvent::Customers(vec![anna]));
    answer(&mut harness, &worker, week_watch(), vec![own.clone()]);
    worker.commands();
    (harness, worker, own)
}

// The app asks the rule itself, as the sheet does: the entry does not move first and then go back.
#[rstest::rstest]
#[case::german("de", "Mo 14.12.", "Fr 18.12.", BANNER, SENTENCE)]
#[case::english(
    "en",
    "Mon 14 Dec",
    "Fri 18 Dec",
    "The change could not be saved.",
    "Anna has been deleted. New or upcoming calendar entries are not possible for this customer."
)]
fn a_drag_the_rule_refuses_is_not_sent_and_moves_nothing(
    #[case] locale: &str,
    #[case] from: &str,
    #[case] to: &str,
    #[case] title: &str,
    #[case] sentence: &str,
) {
    let (mut harness, worker, own) = with_entry_of_anna(locale, TODAY);
    let (at, target) = (point(&harness, from, "10:40"), point(&harness, to, "10:40"));

    press_and_move(&mut harness, at, target);
    button(&mut harness, target, false);

    // The very frame of the drop, before any answer could come.
    assert_eq!(harness.state().entries(), [own]);
    harness.run();
    harness.get_by_label(title);
    harness.get_by_label(sentence);
    assert!(block_in(&harness, "Shooting, 10:00–12:00, A", from));
    assert_eq!(worker.commands(), []);
}

#[test]
fn an_entry_that_is_upcoming_for_a_deleted_customer_already_can_be_dragged_on() {
    let (mut harness, worker, own) = with_entry_of_anna("de", date(2026, 12, 17));
    let (from, to) = (
        point(&harness, "Do 17.12.", "10:40"),
        point(&harness, "Fr 18.12.", "10:40"),
    );

    drag(&mut harness, from, to);

    let sent = worker.commands();
    assert!(
        matches!(sent.as_slice(), [StoreCommand::UpdateEntry(id, ..)] if *id == own.id),
        "{sent:?}"
    );
    assert!(harness.query_by_label(BANNER).is_none());
}

// Her booking is still to come, as a second running app can leave it; the app sends the link, storage refuses it.
#[test]
fn an_entry_storage_refuses_to_link_for_a_deleted_customer_says_so_by_their_name() {
    let dir = tempfile::tempdir().unwrap();
    let (db, studio, anna) = with_anna(&dir);
    let today = oh3_core::local(wednesday()).0;
    let booking = oh3_ui::test_support::booking(1, 1, today).booking;
    let booking = NewBooking {
        customer: anna,
        day: booking.day,
        status: booking.status,
        paid: booking.paid,
        details: booking.details,
    };
    let booking = db.add_booking(&booking).unwrap().id;
    let alone = shooting(studio, today, EntryLink::Standalone(None));
    db.add_entry(&alone, today).unwrap();
    rusqlite::Connection::open(db.path())
        .unwrap()
        .execute("UPDATE customers SET archived_at = 5", [])
        .unwrap();
    let (mut harness, events) = app_on(db);
    let there = |harness: &Harness<'static, OH3App>, label: &str| harness.query_by_label(label).is_some();
    until(&mut harness, &events, |harness| {
        there(harness, "Shooting, 10:00–12:00, A")
    });
    harness.state_mut().go(oh3_core::Page::Booking(booking));
    until(&mut harness, &events, |harness| {
        there(harness, "Shooting, 10:00–12:00, A")
    });
    click(&mut harness, "Eintrag zuordnen");

    click(&mut harness, "10:00–12:00 A: Shooting");

    until(&mut harness, &events, |harness| there(harness, BANNER));
    harness.get_by_label(SENTENCE);
    drop(harness);
    let stored = Database::open_in(dir.path()).unwrap();
    assert_eq!(stored.entries_of_booking(booking).unwrap(), []);
}
