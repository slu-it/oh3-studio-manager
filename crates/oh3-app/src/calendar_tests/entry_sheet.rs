//! The calendar's actions in the app: New entry, a click on a slot, a block or a chip open the entry sheet, and the
//! app watches the sheet's day while it is open.

use super::app::{app, watched, week_of};
use super::*;
use crate::app::OH3App;
use crate::test_support::click_sidebar;
use oh3_core::TypePattern;
use oh3_core::{Language, NewEntry};
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent, Watch};
use oh3_ui::test_support::press;

/// 2026-12-14 23:30 in Berlin.
fn late() -> Timestamp {
    "2026-12-14T22:30:00Z".parse().unwrap()
}

/// 2026-12-15 00:10 in Berlin.
fn after_midnight() -> Timestamp {
    "2026-12-14T23:10:00Z".parse().unwrap()
}

/// The app on `clock` with studios A and B confirmed.
fn app_at(clock: fn() -> Timestamp) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(clock)
        .with_settings(crate::test_support::week_settings(), Language::German);
    let mut harness = Harness::builder()
        .with_size(vec2(1200.0, 800.0))
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Studios(vec![
        coloured(1, "A", StudioColor::Blue),
        coloured(2, "B", StudioColor::Orange),
    ]));
    harness.run();
    (harness, worker)
}

pub(super) fn combo(harness: &Harness<'static, OH3App>, label: &str) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, label)
        .value()
        .unwrap_or_default()
}

/// The sheet's studio, date, start and end as it shows them.
pub(super) fn sheet(harness: &Harness<'static, OH3App>) -> (String, String, String, String) {
    harness.get_by_role_and_label(Role::Label, "Neuer Kalendereintrag");
    let date = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|label| label.starts_with("Datum, "))
        .unwrap_or_default();
    (
        combo(harness, "Studio"),
        date,
        combo(harness, "Beginn"),
        combo(harness, "Ende"),
    )
}

pub(super) fn expect(studio: &str, date: &str, start: &str, end: &str) -> (String, String, String, String) {
    (studio.to_owned(), date.to_owned(), start.to_owned(), end.to_owned())
}

#[test]
fn new_entry_opens_a_sheet_today_at_the_next_full_hour_for_one_hour_in_the_first_studio() {
    let (mut harness, _worker) = app();

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(
        sheet(&harness),
        expect("A", "Datum, Montag, 14. Dezember 2026", "12:00", "13:00")
    );
}

#[rstest::rstest]
#[case::late(late, "Datum, Montag, 14. Dezember 2026", "23:00", "24:00")]
#[case::after_midnight(after_midnight, "Datum, Dienstag, 15. Dezember 2026", "01:00", "02:00")]
fn new_entry_fits_the_day_and_follows_the_clock(
    #[case] clock: fn() -> Timestamp,
    #[case] date: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, _worker) = app_at(clock);

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(sheet(&harness), expect("A", date, start, end));
}

#[test]
fn new_entry_on_a_studio_page_takes_that_studio() {
    let (mut harness, _worker) = app();
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(sheet(&harness).0, "B");
}

#[test]
fn new_entry_on_the_overview_takes_the_first_studio_the_filter_shows() {
    let (mut harness, _worker) = app();
    harness.get_by_role_and_label(Role::CheckBox, "A").click();
    harness.run();

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(sheet(&harness).0, "B");
}

#[test]
fn new_entry_with_every_studio_hidden_takes_the_first_studio() {
    let (mut harness, _worker) = app();
    for studio in ["A", "B"] {
        harness.get_by_role_and_label(Role::CheckBox, studio).click();
        harness.run();
    }

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(sheet(&harness).0, "A");
}

#[test]
fn command_n_opens_the_sheet() {
    let (mut harness, _worker) = app();

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();

    assert_eq!(sheet(&harness).1, "Datum, Montag, 14. Dezember 2026");
}

/// Clicks the slot of `minutes` after midnight in the column headed `header`.
fn click_slot(harness: &mut Harness<'static, OH3App>, header: &str, minutes: f32) {
    let column = rect_of(harness, Role::Label, header);
    let state = harness.state().shown_calendar();
    let y = column.bottom() + oh3_ui::style::DAY_EDGE + minutes / 60.0 * state.hour_height() - state.offset();
    click_at_app(harness, pos2(column.center().x, y));
}

fn click_at_app(harness: &mut Harness<'static, OH3App>, pos: Pos2) {
    harness.hover_at(pos);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

#[test]
fn a_click_on_a_slot_of_the_combined_week_opens_a_sheet_there_in_the_first_studio() {
    let (mut harness, _worker) = app();

    click_slot(&mut harness, "Di 15.12.", 10.0 * 60.0 + 7.0);

    assert_eq!(
        sheet(&harness),
        expect("A", "Datum, Dienstag, 15. Dezember 2026", "10:00", "11:00")
    );
}

#[test]
fn a_click_on_a_slot_on_a_studio_page_opens_a_sheet_in_that_studio() {
    let (mut harness, _worker) = app();
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    click_slot(&mut harness, "Mi 16.12.", 15.0 * 60.0 + 40.0);

    assert_eq!(
        sheet(&harness),
        expect("B", "Datum, Mittwoch, 16. Dezember 2026", "15:30", "16:30")
    );
}

#[test]
fn a_click_on_a_studios_column_of_the_combined_day_opens_a_sheet_in_that_studio() {
    let (mut harness, _worker) = app();
    click(&mut harness, "Tag");

    click_slot(&mut harness, "B", 9.0 * 60.0 + 59.0);

    assert_eq!(
        sheet(&harness),
        expect("B", "Datum, Montag, 14. Dezember 2026", "09:45", "10:45")
    );
}

/// The calendar's current watch with `entries` as the worker's answer to it.
pub(super) fn answer(
    harness: &mut Harness<'static, OH3App>,
    worker: &FakeWorker,
    watch: Watch,
    entries: Vec<CalendarEntry>,
) {
    worker.emit(StoreEvent::Entries(watch, entries));
    harness.run();
}

pub(super) fn week_watch() -> Watch {
    Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    }
}

#[test]
fn a_click_on_a_block_opens_the_edit_sheet_of_that_entry() {
    let (mut harness, worker) = app();
    let stored = entry(7, 2, TODAY, "10:00", "12:00", "Shooting", Some(1));
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    answer(&mut harness, &worker, week_watch(), vec![stored]);

    click(&mut harness, "Shooting, 10:00–12:00, B, Event");

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
    assert_eq!(combo(&harness, "Studio"), "B");
    assert_eq!(combo(&harness, "Eintragsart"), "Event");
    assert_eq!(combo(&harness, "Beginn"), "10:00");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Titel")
            .value()
            .as_deref(),
        Some("Shooting")
    );
}

#[test]
fn a_click_on_a_month_chip_opens_the_edit_sheet_of_that_entry() {
    let (mut harness, worker) = app();
    click(&mut harness, "Monat");
    let month = Watch {
        calendar: Some(crate::app::calendar_wiring::with_breaks(
            CalendarView::new(CalendarMode::Month, TODAY).range(),
        )),
        sheet_day: None,
        booking: None,
        customer: None,
    };
    answer(
        &mut harness,
        &worker,
        month,
        vec![entry(7, 1, TODAY, "10:00", "12:00", "Shooting", None)],
    );

    click(&mut harness, "Shooting, 10:00–12:00, A");

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
}

#[test]
fn saving_a_new_entry_sends_it_to_the_worker_and_keeps_the_sheet_until_the_answer() {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Eintrag");
    let _ = worker.commands();

    click(&mut harness, "Speichern");

    let commands = worker.commands();
    let [
        StoreCommand::SaveEntry {
            editing: None,
            entry: new,
            ..
        },
    ] = &commands[..]
    else {
        panic!("{commands:?}")
    };
    let NewEntry { studio, time, .. } = &**new;
    assert_eq!(*studio, id(1));
    assert_eq!(
        *time,
        TimeRange::new(
            at(TODAY, Quarter::from_hm(12, 0).unwrap()),
            at(TODAY, Quarter::from_hm(13, 0).unwrap())
        )
        .unwrap()
    );
    assert!(harness.state_mut().dialogs_mut().is_open(), "closed before the answer");
    // Closing the sheet stops watching its day.
    worker.emit(StoreEvent::Saved(
        oh3_ui::store::SaveId(1),
        Ok(oh3_ui::test_support::saved_entry()),
    ));
    harness.run();
    assert_eq!(worker.commands(), [StoreCommand::Watch(week_watch())]);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "sheet still open");
}

#[test]
fn the_app_watches_the_sheets_day_while_it_is_open_and_stops_when_it_closes() {
    let (mut harness, worker) = app();
    assert_eq!(watched(&worker), [Some(week_of(TODAY))]);

    click(&mut harness, "Neuer Eintrag");
    let day = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: Some(super::app::day_of(TODAY)),
        booking: None,
        customer: None,
    };
    assert_eq!(worker.commands(), [StoreCommand::Watch(day)]);

    click(&mut harness, "Abbrechen");
    assert_eq!(worker.commands(), [StoreCommand::Watch(week_watch())]);
}

fn open_new_entry(harness: &mut Harness<'static, OH3App>, _worker: &FakeWorker) {
    click(harness, "Neuer Eintrag");
}

/// Opens the sheet of an entry from 10:00 on Monday to 02:00 on Tuesday.
fn open_entry_over_midnight(harness: &mut Harness<'static, OH3App>, worker: &FakeWorker) {
    let stored = entry_between(
        7,
        1,
        (TODAY, "10:00"),
        (TODAY.tomorrow().unwrap(), "02:00"),
        "Nachtschicht",
        Some(1),
    );
    worker.emit(StoreEvent::EntryTypes(vec![kind(1, "Event", TypePattern::Plain)]));
    answer(harness, worker, week_watch(), vec![stored]);
    click(harness, "Nachtschicht, 10:00–24:00, A, Event");
    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
}

#[rstest::rstest]
// Monday in Berlin (UTC+1), the longest break (an hour) more on each side.
#[case::a_new_entry(open_new_entry, "2026-12-15T00:00:00Z")]
// The kept time ends at 02:00 on Tuesday: the longest break reaches 03:00.
#[case::a_kept_time_over_midnight(open_entry_over_midnight, "2026-12-15T02:00:00Z")]
fn the_sheets_day_is_watched_a_break_beyond_it(
    #[case] open: fn(&mut Harness<'static, OH3App>, &FakeWorker),
    #[case] until: &str,
) {
    let (mut harness, worker) = app();
    let _ = worker.commands();

    open(&mut harness, &worker);

    let sheet_days: Vec<_> = worker
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            StoreCommand::Watch(watch) => watch.sheet_day,
            _ => None,
        })
        .collect();
    let day = TimeRange::new("2026-12-13T22:00:00Z".parse().unwrap(), until.parse().unwrap()).unwrap();
    assert_eq!(sheet_days.last(), Some(&day), "{sheet_days:?}");
}

#[test]
fn picking_another_date_in_the_sheet_watches_that_day() {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Eintrag");
    let _ = worker.commands();

    click(&mut harness, "Datum, Montag, 14. Dezember 2026");
    click(&mut harness, "Mittwoch, 16. Dezember 2026");

    let day = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: Some(super::app::day_of(date(2026, 12, 16))),
        booking: None,
        customer: None,
    };
    assert_eq!(worker.commands(), [StoreCommand::Watch(day)]);
}

#[test]
fn the_overlap_warning_uses_the_entries_the_worker_answered_for_the_sheets_day() {
    let (mut harness, worker) = app();
    click(&mut harness, "Neuer Eintrag");
    let watch = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: Some(super::app::day_of(TODAY)),
        booking: None,
        customer: None,
    };
    assert!(harness.query_by_label("Überschneidet sich mit:").is_none());

    answer(
        &mut harness,
        &worker,
        watch,
        vec![entry(7, 1, TODAY, "12:30", "14:00", "Shooting", None)],
    );

    harness.get_by_label("Überschneidet sich mit:");
    harness.get_by_label("12:30–14:00 Shooting");
}

#[test]
fn the_calendar_shortcuts_stop_while_the_sheet_is_open() {
    let (mut harness, _worker) = app();
    click(&mut harness, "Neuer Eintrag");

    press(&mut harness, egui::Key::D);

    assert_eq!(harness.state().calendar().mode(), CalendarMode::Week);
}
