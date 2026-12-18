//! The day view on a booking's page in the app: what it watches and leaves of the other calendars, its entries from both
//! lists, the sheets it opens for the booking and the drops it stores.

use super::app::{app_with, week_of};
use super::drag::point;
use super::drag_entry::{range, update_of};
use super::entry_sheet::{answer, expect, sheet};
use super::*;
use crate::app::OH3App;
use crate::settings::Settings;
use crate::settings::tests::MemoryStorage;
use crate::store::{Failure, FailureKind, FakeWorker, SaveId, SavedId, StoreCommand, StoreEvent, Watch};
use crate::test_support::{booked, booking_id, customer, drag, heading, id, with_entry};
use eframe::App as _;
use oh3_core::{BookingId, BookingStatus, BookingSummary, EntryLink, Page};
use rstest::rstest;

const BOOKING: BookingId = booking_id(5);
/// The booking's day: not today.
const WEDNESDAY: Date = date(2026, 12, 16);
const DATE: &str = "Datum, Mittwoch, 16. Dezember 2026";
const OWN: &str = "Shooting, 14:00–16:00, A, Buchung bestätigt";

/// "Shooting" in studio A on Wednesday from 14:00 to 16:00, part of [`BOOKING`].
fn own() -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Booking(BOOKING),
        ..entry(1, 1, WEDNESDAY, "14:00", "16:00", "Shooting", None)
    }
}

/// "Miete" in studio B from 14:00 to 15:00, on its own.
fn other() -> CalendarEntry {
    entry(2, 2, WEDNESDAY, "14:00", "15:00", "Miete", None)
}

/// Anna's booking with `status` on `day` and, in its summary, one entry from `from` to `to` o'clock.
fn booking(status: BookingStatus, day: Date, (from, to): (u8, u8)) -> BookingSummary {
    with_entry(booked(5, 1, day, status, "Hochzeit", ""), 1, from, to)
}

fn watch_of(day: Date) -> Watch {
    Watch {
        calendar: Some(oh3_core::day_range(day)),
        sheet_day: None,
        booking: Some(BOOKING),
        customer: None,
    }
}

/// The app on the page of the booking with `status`, which the worker answered with `entries` for its day and
/// `booking_entries` for the booking; the commands so far are drained.
fn page(
    status: BookingStatus,
    entries: Vec<CalendarEntry>,
    booking_entries: Vec<CalendarEntry>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = overview(status);
    harness.state_mut().go(Page::Booking(BOOKING));
    harness.run();
    worker.emit(StoreEvent::BookingEntries(BOOKING, booking_entries));
    answer(&mut harness, &worker, watch_of(WEDNESDAY), entries);
    worker.commands();
    (harness, worker)
}

/// The app on the Overview in Day mode, today, with the booking confirmed; the commands so far are drained.
fn overview(status: BookingStatus) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app_with(Settings::default());
    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna", "", "")]));
    worker.emit(StoreEvent::Bookings(vec![booking(status, WEDNESDAY, (14, 16))]));
    harness.run();
    worker.commands();
    (harness, worker)
}

/// The app on the page of the confirmed booking, with its entry and another.
fn confirmed() -> (Harness<'static, OH3App>, FakeWorker) {
    page(BookingStatus::Confirmed, vec![own(), other()], vec![own()])
}

/// The app on the page of the cancelled booking: its entry is only in the booking's list.
fn cancelled() -> (Harness<'static, OH3App>, FakeWorker) {
    page(BookingStatus::Cancelled, vec![other()], vec![own()])
}

fn go(harness: &mut Harness<'static, OH3App>, page: Page) {
    harness.state_mut().go(page);
    harness.run();
}

#[rstest]
#[case::to_the_overview(Page::Overview, Some(oh3_core::day_range(TODAY)))]
#[case::to_a_studio(Page::Studio(id(1)), Some(week_of(TODAY)))]
#[case::to_the_table(Page::Bookings, Some(oh3_core::day_range(WEDNESDAY)))]
fn the_page_watches_its_day_and_its_booking_while_it_is_open(#[case] next: Page, #[case] calendar: Option<TimeRange>) {
    let (mut harness, worker) = overview(BookingStatus::Confirmed);

    go(&mut harness, Page::Booking(BOOKING));
    assert_eq!(worker.commands(), [StoreCommand::Watch(watch_of(WEDNESDAY))]);

    go(&mut harness, next);
    let left = Watch {
        calendar,
        sheet_day: None,
        booking: None,
        customer: None,
    };
    assert_eq!(worker.commands(), [StoreCommand::Watch(left)]);
}

#[test]
fn the_number_of_people_working_from_the_worker_marks_the_blocks_on_the_page() {
    let (mut harness, worker) = overview(BookingStatus::Confirmed);
    super::app::one_person_for_events(&worker);
    let typed = |entry: CalendarEntry| CalendarEntry {
        kind: Some(crate::test_support::type_id(1)),
        ..entry
    };

    go(&mut harness, Page::Booking(BOOKING));
    answer(
        &mut harness,
        &worker,
        watch_of(WEDNESDAY),
        vec![typed(own()), typed(other())],
    );

    let own = "Shooting, 14:00–16:00, A, Event, Buchung bestätigt, Personalkonflikt";
    harness.get_by_role_and_label(Role::Button, own);
}

#[test]
fn visiting_the_page_changes_neither_date_nor_mode_nor_zoom_of_the_other_calendars() {
    let (mut harness, _worker) = overview(BookingStatus::Confirmed);
    click(&mut harness, "Woche");
    let before = harness.state().calendar().settings();

    go(&mut harness, Page::Booking(BOOKING));
    click(&mut harness, "Vergrößern");
    assert_eq!(harness.state().booking_calendar().date(), WEDNESDAY);
    go(&mut harness, Page::Overview);

    let state = harness.state();
    assert_eq!(
        (state.calendar().date(), state.studio_calendar().date()),
        (TODAY, TODAY)
    );
    assert_eq!(state.calendar().settings(), before);
    harness.get_by_label("KW 51 · 14.–20. Dez. 2026");
}

#[test]
fn the_zoom_of_the_page_stays_while_the_app_runs_and_is_not_stored() {
    let (mut harness, _worker) = confirmed();
    let mut before = MemoryStorage::default();
    harness.state_mut().save(&mut before);

    click(&mut harness, "Vergrößern");
    go(&mut harness, Page::Bookings);
    go(&mut harness, Page::Booking(BOOKING));

    let span = harness.state().booking_calendar().span().hours();
    assert!((span - 11.2).abs() < 0.01, "{span}");
    let mut after = MemoryStorage::default();
    harness.state_mut().save(&mut after);
    assert_eq!(after.0, before.0);
}

#[rstest]
#[case::a_page_without_a_calendar(Page::Bookings)]
#[case::the_overview(Page::Overview)]
#[case::a_studio(Page::Studio(id(1)))]
fn coming_back_scrolls_to_an_hour_before_the_first_entry_again(#[case] other: Page) {
    let (mut harness, _worker) = confirmed();
    click(&mut harness, "Vergrößern");
    click(&mut harness, "Vergrößern");
    let at = point(&harness, "A", "14:30");
    wheel(&mut harness, at, -300.0);
    let top = |harness: &Harness<'static, OH3App>| {
        let calendar = harness.state().booking_calendar();
        calendar.offset() / calendar.hour_height()
    };
    assert!(top(&harness) < 11.0, "setup: {}", top(&harness));

    go(&mut harness, other);
    go(&mut harness, Page::Booking(BOOKING));

    assert!((top(&harness) - 13.0).abs() < 0.05, "{}", top(&harness));
}

/// The hours are lower or taller than when the page was left. For a late entry in taller ones the offset is past the end of
/// the day as it was drawn last.
#[rstest]
#[case::lower((14, 16), 800.0, 600.0, 13.0)]
#[case::taller((20, 21), 600.0, 900.0, 19.0)]
fn coming_back_with_another_height_scrolls_to_the_hour_before_the_first_entry(
    #[case] entry: (u8, u8),
    #[case] before: f32,
    #[case] after: f32,
    #[case] hour: f32,
) {
    let (mut harness, worker) = overview(BookingStatus::Confirmed);
    worker.emit(StoreEvent::Bookings(vec![booking(
        BookingStatus::Confirmed,
        WEDNESDAY,
        entry,
    )]));
    harness.set_size(vec2(1200.0, before));
    go(&mut harness, Page::Booking(BOOKING));
    // Three hours show.
    for _ in 0..7 {
        click(&mut harness, "Vergrößern");
    }
    let height = harness.state().booking_calendar().hour_height();
    go(&mut harness, Page::Bookings);
    harness.set_size(vec2(1200.0, after));
    harness.run();

    go(&mut harness, Page::Booking(BOOKING));

    let calendar = harness.state().booking_calendar();
    assert!((calendar.hour_height() - height).abs() > 20.0, "setup: {height}");
    let top = calendar.offset() / calendar.hour_height();
    assert!((top - hour).abs() < 0.05, "{top}");
}

#[test]
fn the_other_calendars_open_at_nine_again_after_the_page() {
    for page in [Page::Overview, Page::Studio(id(1))] {
        let (mut harness, _worker) = overview(BookingStatus::Confirmed);
        go(&mut harness, page);
        let body = harness.ctx.content_rect().center() + vec2(100.0, 100.0);
        wheel(&mut harness, body, -600.0);
        let nine = 9.0 * harness.state().shown_calendar().hour_height();
        assert!(harness.state().shown_calendar().offset() < nine - 50.0, "setup");

        go(&mut harness, Page::Booking(BOOKING));
        go(&mut harness, page);

        let offset = harness.state().shown_calendar().offset();
        assert!((offset - nine).abs() < 0.5, "{page:?}: {offset} {nine}");
    }
}

#[rstest]
#[case::confirmed(confirmed, OWN)]
#[case::cancelled(cancelled, "Shooting, 14:00–16:00, A, Buchung storniert")]
fn its_entries_are_drawn_once_among_the_others_and_open_their_sheets(
    #[case] page: fn() -> (Harness<'static, OH3App>, FakeWorker),
    #[case] block: &str,
) {
    for (label, title) in [(block, "Shooting"), ("Miete, 14:00–15:00, B", "Miete")] {
        let (mut harness, _worker) = page();

        // Panics when there is none or more than one.
        click(&mut harness, label);

        harness.get_by_role_and_label(Role::Label, "Termin bearbeiten");
        let shown = harness.get_by_role_and_label(Role::TextInput, "Titel").value();
        assert_eq!(shown.as_deref(), Some(title));
    }
}

#[rstest]
#[case::confirmed(confirmed)]
#[case::cancelled(cancelled)]
fn its_entry_is_dragged_and_shown_at_its_new_time_at_once(
    #[case] page: fn() -> (Harness<'static, OH3App>, FakeWorker),
) {
    let (mut harness, worker) = page();
    let (from, to) = (point(&harness, "A", "15:00"), point(&harness, "B", "17:00"));

    drag(&mut harness, from, to);

    let time = range(WEDNESDAY, "16:00", "18:00");
    assert_eq!(worker.commands(), [update_of(own(), time)]);
    assert_eq!(
        harness.query_all_by_label_contains("Shooting, 16:00–18:00, A").count(),
        1
    );
    assert_eq!(harness.state().booking_entries()[0].time, time);
}

#[test]
fn a_dropped_entry_is_at_its_new_time_at_once_in_both_lists_in_start_order() {
    let later = CalendarEntry {
        link: EntryLink::Booking(BOOKING),
        ..entry(8, 1, WEDNESDAY, "16:00", "17:00", "Abbau", None)
    };
    let both = vec![own(), later.clone()];
    let (mut harness, _worker) = page(BookingStatus::Confirmed, both.clone(), both);
    let (from, to) = (point(&harness, "A", "15:00"), point(&harness, "A", "19:00"));

    drag(&mut harness, from, to);

    // The worker has not answered.
    let moved = CalendarEntry {
        time: range(WEDNESDAY, "18:00", "20:00"),
        ..own()
    };
    let shown = [later, moved];
    assert_eq!(harness.state().entries(), shown);
    assert_eq!(harness.state().booking_entries(), shown);
}

/// The text of the booking's field in the open sheet, and whether the date is locked.
fn link(harness: &Harness<'static, OH3App>) -> (Option<String>, bool) {
    let field = harness.get_by_role_and_label(Role::ComboBox, "Buchung").value();
    let date = harness.get_by_role_and_label(Role::Button, DATE);
    (field, date.accesskit_node().is_disabled())
}

#[rstest]
fn a_click_on_empty_space_opens_a_sheet_there_for_the_booking(
    #[values(
        (BookingStatus::Confirmed, "Bestätigt, Hochzeit, Anna"),
        (BookingStatus::Cancelled, "Storniert, Hochzeit, Anna")
    )]
    (status, field): (BookingStatus, &str),
) {
    let (mut harness, _worker) = page(status, vec![other()], vec![own()]);
    let at = point(&harness, "B", "17:20");

    drag(&mut harness, at, at);

    assert_eq!(sheet(&harness), expect("B", DATE, "17:15", "18:15"));
    assert_eq!(link(&harness), (Some(field.to_owned()), true));
}

#[test]
fn a_range_dragged_opens_a_sheet_over_it_for_the_booking() {
    let (mut harness, _worker) = confirmed();
    let (from, to) = (point(&harness, "B", "16:05"), point(&harness, "B", "18:20"));

    drag(&mut harness, from, to);

    assert_eq!(sheet(&harness), expect("B", DATE, "16:00", "18:30"));
    assert_eq!(link(&harness), (Some("Bestätigt, Hochzeit, Anna".to_owned()), true));
}

/// On another day than today the studio's core hours begin the entry; the Overview's filter has no say here.
#[rstest]
#[case::another_day(WEDNESDAY, DATE, "10:00", "11:00")]
#[case::today(TODAY, "Datum, Montag, 14. Dezember 2026", "12:00", "13:00")]
fn cmd_or_ctrl_n_opens_a_sheet_on_the_bookings_day_for_the_booking(
    #[case] day: Date,
    #[case] button: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = overview(BookingStatus::Confirmed);
    harness.get_by_role_and_label(Role::CheckBox, "A").click();
    harness.run();
    worker.emit(StoreEvent::Bookings(vec![booking(
        BookingStatus::Confirmed,
        day,
        (14, 16),
    )]));
    go(&mut harness, Page::Booking(BOOKING));

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();

    assert_eq!(sheet(&harness), expect("A", button, start, end));
    let field = harness.get_by_role_and_label(Role::ComboBox, "Buchung").value();
    assert_eq!(field.as_deref(), Some("Bestätigt, Hochzeit, Anna"));
}

#[test]
fn another_day_of_the_booking_is_followed_with_the_next_lists() {
    let (mut harness, worker) = confirmed();
    let thursday = date(2026, 12, 17);
    let moved = CalendarEntry {
        link: EntryLink::Booking(BOOKING),
        ..entry(1, 1, thursday, "14:00", "16:00", "Shooting", None)
    };

    worker.emit(StoreEvent::Bookings(vec![booking(
        BookingStatus::Confirmed,
        thursday,
        (14, 16),
    )]));
    worker.emit(StoreEvent::Entries(watch_of(WEDNESDAY), vec![other()]));
    worker.emit(StoreEvent::BookingEntries(BOOKING, vec![moved]));
    harness.run();

    assert_eq!(worker.commands(), [StoreCommand::Watch(watch_of(thursday))]);
    harness.get_by_role_and_label(Role::Button, OWN);
    assert!(harness.query_by_label_contains("Miete").is_none(), "of the day before");
    assert_eq!(harness.state().booking_calendar().date(), thursday);
}

/// The save is answered before the list with the moved entries comes, or that list cannot be read.
#[rstest]
#[case::then_the_list(StoreEvent::Bookings(vec![booking(BookingStatus::Confirmed, date(2026, 12, 17), (14, 16))]))]
#[case::the_list_cannot_be_read(StoreEvent::Failed(Failure::new(FailureKind::Load, "disk I/O error")))]
fn another_day_picked_in_the_sheet_keeps_the_hour_before_the_first_entry_at_the_top(#[case] then: StoreEvent) {
    let (mut harness, worker) = confirmed();
    // Three hours show.
    for _ in 0..7 {
        click(&mut harness, "Vergrößern");
    }
    click(&mut harness, "Bearbeiten");
    click(&mut harness, DATE);
    click(&mut harness, "Donnerstag, 17. Dezember 2026");
    click(&mut harness, "Speichern");
    let top = |harness: &Harness<'static, OH3App>| {
        let calendar = harness.state().booking_calendar();
        assert_eq!(calendar.date(), date(2026, 12, 17), "setup");
        calendar.offset() / calendar.hour_height()
    };

    worker.emit(StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(BOOKING))));
    harness.run();
    let before = top(&harness);
    worker.emit(then);
    harness.run();

    for top in [before, top(&harness)] {
        assert!((top - 13.0).abs() < 0.05, "{top}");
    }
    // The page was opened from the Overview: that is the way back; the table is a sidebar click away.
    click(&mut harness, "Zurück zur Übersicht");
    go(&mut harness, Page::Bookings);
    let row = "Bestätigt, Nicht bezahlt, Do., 17.12.2026, Anna, Hochzeit, A 14:00–16:00";
    harness.get_by_role_and_label(Role::Button, row);
}

#[test]
fn another_bookings_page_opens_at_that_bookings_first_entry() {
    let (mut harness, worker) = confirmed();
    click(&mut harness, "Vergrößern");
    click(&mut harness, "Vergrößern");
    let mut morning = with_entry(booked(6, 1, WEDNESDAY, BookingStatus::Confirmed, "Taufe", ""), 2, 8, 9);
    morning.entries[0].id = crate::test_support::entry_id(9);
    worker.emit(StoreEvent::Bookings(vec![
        booking(BookingStatus::Confirmed, WEDNESDAY, (14, 16)),
        morning,
    ]));
    harness.run();

    // Straight from one to the other, as by "Zur Buchung" in the sheet of a faded entry.
    go(&mut harness, Page::Booking(booking_id(6)));

    assert_eq!(heading(&harness), "Taufe");
    let calendar = harness.state().booking_calendar();
    let top = calendar.offset() / calendar.hour_height();
    assert!((top - 7.0).abs() < 0.05, "{top}");
    let watch = Watch {
        booking: Some(booking_id(6)),
        ..watch_of(WEDNESDAY)
    };
    assert_eq!(worker.commands(), [StoreCommand::Watch(watch)]);
}
