//! The calendar in the app: on the Overview and a studio's page, the watch, the clock and the settings.

use super::*;
use crate::app::OH3App;
use crate::app::calendar_wiring::with_breaks;
use crate::test_support::click_sidebar;
use eframe::{App as _, Storage as _};
use oh3_core::Language;
use oh3_ui::settings::Settings;
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent, Watch};
use oh3_ui::test_support::MemoryStorage;
use oh3_ui::test_support::heading;

/// The app at the acceptance size (1200 × 800) on the fixed clock with `settings`, studios A and B confirmed.
pub(super) fn app_with(settings: Settings) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(now)
        .with_settings(settings, Language::German);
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

pub(super) fn app() -> (Harness<'static, OH3App>, FakeWorker) {
    app_with(crate::test_support::week_settings())
}

/// The calendar ranges the app asked the worker to watch, in order.
pub(super) fn watched(worker: &FakeWorker) -> Vec<Option<TimeRange>> {
    worker
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            StoreCommand::Watch(Watch { calendar, .. }) => Some(calendar),
            _ => None,
        })
        .collect()
}

/// The range watched for the week of `monday`: its days and a break before and after them.
pub(super) fn week_of(monday: Date) -> TimeRange {
    with_breaks(CalendarView::new(CalendarMode::Week, monday).range())
}

/// The range watched for `day`: the day and a break before and after it.
pub(super) fn day_of(day: Date) -> TimeRange {
    with_breaks(oh3_core::day_range(day))
}

#[test]
fn the_overview_shows_its_title_then_the_toolbar_then_this_week_with_today_marked() {
    let (mut harness, _worker) = app();
    // The calendar as wide as at the acceptance size without the unpaid panel, which takes the sidebar's width.
    harness.set_size(vec2(1200.0 + oh3_ui::style::SIDEBAR_WIDTH, 800.0));
    harness.run();

    assert_eq!(heading(&harness), "Übersicht");
    let title = harness.get_by_role(Role::Heading).rect();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!(
        title.bottom() <= range.top() && range.bottom() <= monday.top(),
        "{title:?} {range:?} {monday:?}"
    );
    let accent = harness.ctx.global_style().visuals.hyperlink_color;
    assert_eq!(painted_one(&harness, "Mo 14.12.").1, accent);
    // With the calendar as wide as that the toolbar is one row.
    let rows: Vec<f32> = TOOLBAR
        .map(|label| rect_of(&harness, Role::Button, label).center().y)
        .into();
    let all: Vec<Rect> = TOOLBAR.map(|label| rect_of(&harness, Role::Button, label)).into();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();
    assert!(rows.iter().all(|y| (y - rows[0]).abs() < 1.0), "{all:?} {range:?}");
}

#[test]
fn the_overview_watches_the_shown_week_and_after_next_the_following_week() {
    let (mut harness, worker) = app();
    assert_eq!(watched(&worker), [Some(week_of(TODAY))]);

    click(&mut harness, "Weiter");

    // `commands` drains: only the new watch is left.
    assert_eq!(watched(&worker), [Some(week_of(date(2026, 12, 21)))]);
}

/// The time from `start` to `end`, each a UTC instant ("2026-12-13T22:45:00Z").
fn utc(start: &str, end: &str) -> TimeRange {
    TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap()
}

#[test]
fn the_watch_reaches_a_break_beyond_the_shown_days() {
    let (_harness, worker) = app();

    // Monday to Sunday in Berlin (UTC+1), the longest break (an hour) more on each side: an end and a start a break
    // apart count, whatever the break set.
    let week = utc("2026-12-13T22:00:00Z", "2026-12-21T00:00:00Z");
    assert_eq!(watched(&worker), [Some(week)]);
}

#[test]
fn the_overview_draws_the_watched_entries() {
    let (mut harness, worker) = app();
    let watch = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    };

    worker.emit(StoreEvent::Entries(
        watch,
        vec![entry(1, 2, TODAY, "10:00", "12:00", "Shooting", None)],
    ));
    harness.run();

    harness.get_by_role_and_label(Role::Button, "Shooting, 10:00–12:00, B");
}

#[test]
fn a_studio_page_shows_its_header_and_only_its_entries() {
    let (mut harness, worker) = app();
    let watch = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    };
    worker.emit(StoreEvent::Entries(
        watch,
        vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            entry(2, 2, TODAY, "10:00", "12:00", "Of B", None),
        ],
    ));
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    assert_eq!(heading(&harness), "B");
    let edit = harness.get_by_role_and_label(Role::Button, "Bearbeiten").rect();
    let range = harness.get_by_label("KW 51 · 14.–20. Dez. 2026").rect();
    assert!(edit.bottom() <= range.top(), "{edit:?} {range:?}");
    harness.get_by_role_and_label(Role::Button, "Of B, 10:00–12:00, B");
    assert!(harness.query_by_label_contains("Of A").is_none());
}

#[test]
fn the_grid_settles_at_nine_when_the_hour_height_changes_with_the_page() {
    // The Overview's filter row is above its grid; a studio's page has none, so the hours are taller there. The scroll
    // area would spring back from a nine o'clock offset set against the Overview's shorter content for many frames,
    // and `click_sidebar` runs only a few. A low window makes the difference large, but not so low that the hours are
    // at their minimum height on both pages.
    let (mut harness, _worker) = crate::test_support::harness_with(
        "de",
        vec![
            coloured(1, "A", StudioColor::Blue),
            coloured(2, "B", StudioColor::Orange),
        ],
    );
    harness.set_size(harness.ctx.content_rect().size() + vec2(0.0, 50.0));
    harness.run();
    let overview = harness.state().calendar().hour_height();

    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    let calendar = harness.state().studio_calendar();
    assert!(
        calendar.hour_height() > overview + 1.0,
        "{} {overview}",
        calendar.hour_height()
    );
    assert!(
        (calendar.offset() - 9.0 * calendar.hour_height()).abs() < 0.5,
        "{}",
        calendar.offset()
    );
}

/// Emits the type "Event" (1), which needs a person, and one person working.
pub(super) fn one_person_for_events(worker: &FakeWorker) {
    let mut event = oh3_ui::test_support::kind(1, "Event", oh3_core::TypePattern::Plain);
    event.staffing = oh3_core::StaffingRole::Binds;
    worker.emit(StoreEvent::EntryTypes(vec![event]));
    worker.emit(StoreEvent::Planning(oh3_core::Planning::default()));
}

#[rstest::rstest]
#[case::the_overview(None)]
#[case::a_studio_page(Some("A"))]
fn the_number_of_people_working_from_the_worker_marks_the_blocks(#[case] studio: Option<&str>) {
    let (mut harness, worker) = app();
    if let Some(studio) = studio {
        click_sidebar(&mut harness, "Studios");
        click_sidebar(&mut harness, studio);
    }
    one_person_for_events(&worker);
    let watch = Watch {
        calendar: Some(week_of(TODAY)),
        sheet_day: None,
        booking: None,
        customer: None,
    };
    worker.emit(StoreEvent::Entries(
        watch,
        vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Shooting", Some(1)),
            entry(2, 2, TODAY, "11:00", "13:00", "Portrait", Some(1)),
        ],
    ));
    harness.run();

    harness.get_by_role_and_label(Role::Button, "Shooting, 10:00–12:00, A, Event, Personalkonflikt");
}

#[test]
fn the_mode_and_zoom_are_saved() {
    let (mut harness, _worker) = app();
    click(&mut harness, "Tag");
    click(&mut harness, "Vergrößern");
    let mut storage = MemoryStorage::default();

    harness.state_mut().save(&mut storage);

    assert_eq!(storage.get_string("overview_mode").as_deref(), Some("day"));
    assert_eq!(storage.get_string("overview_hours").as_deref(), Some("11.2"));
}

#[test]
fn the_shortcuts_work_on_the_overview_and_stop_while_a_dialog_is_open() {
    let (mut harness, _worker) = app();
    oh3_ui::test_support::press(&mut harness, egui::Key::ArrowRight);
    harness.get_by_label("KW 52 · 21.–27. Dez. 2026");
    let studio = coloured(1, "A", StudioColor::Blue);
    harness.state_mut().dialogs_mut().ask_delete(&studio);
    harness.run();

    oh3_ui::test_support::press(&mut harness, egui::Key::ArrowRight);
    oh3_ui::test_support::press(&mut harness, egui::Key::D);

    // The open dialog hides the page from screen readers: ask the state.
    let calendar = harness.state().calendar();
    assert_eq!(
        (calendar.mode(), calendar.date()),
        (CalendarMode::Week, date(2026, 12, 21))
    );
}

#[test]
fn a_pinch_does_not_zoom_the_calendar_behind_an_open_dialog() {
    let (mut harness, _worker) = app();
    let studio = coloured(1, "A", StudioColor::Blue);
    harness.state_mut().dialogs_mut().ask_delete(&studio);
    harness.run();
    let span = harness.state().calendar().span();
    let dialog = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect().center();

    harness.hover_at(dialog);
    harness.run();
    harness.event(egui::Event::Zoom(1.5));
    harness.run();

    assert_eq!(harness.state().calendar().span(), span);
}

#[test]
fn the_shortcuts_work_on_a_studio_page_and_stop_while_the_delete_dialog_is_open() {
    let (mut harness, _worker) = app();
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");
    oh3_ui::test_support::press(&mut harness, egui::Key::ArrowRight);
    harness.get_by_label("KW 52 · 21.–27. Dez. 2026");
    click(&mut harness, "Löschen");

    oh3_ui::test_support::press(&mut harness, egui::Key::ArrowRight);
    oh3_ui::test_support::press(&mut harness, egui::Key::D);

    // The open dialog hides the page from screen readers: ask the state.
    let calendar = harness.state().calendar();
    assert_eq!(
        (calendar.mode(), calendar.date()),
        (CalendarMode::Week, date(2026, 12, 21))
    );
}

#[test]
fn hiding_a_studio_in_the_filter_changes_nothing_that_is_saved() {
    let (mut harness, _worker) = app();
    let mut before = MemoryStorage::default();
    harness.state_mut().save(&mut before);

    harness.get_by_role_and_label(Role::CheckBox, "A").click();
    harness.run();
    let mut after = MemoryStorage::default();
    harness.state_mut().save(&mut after);

    assert_eq!(
        harness
            .get_by_role_and_label(Role::CheckBox, "A")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    assert_eq!(after.0, before.0);
}

#[test]
fn the_month_weeks_are_saved_and_a_stored_month_and_weeks_open_the_month() {
    let (mut harness, _worker) = app();
    click(&mut harness, "Monat");
    click(&mut harness, "Vergrößern");
    click(&mut harness, "Vergrößern");
    let mut storage = MemoryStorage::default();

    harness.state_mut().save(&mut storage);

    assert_eq!(storage.get_string("overview_mode").as_deref(), Some("month"));
    assert_eq!(storage.get_string("overview_weeks").as_deref(), Some("4"));
    assert_eq!(storage.get_string("overview_hours").as_deref(), Some("14"));

    let (harness, _worker) = app_with(Settings::load(Some(&storage)));

    harness.get_by_label("Dezember 2026");
    assert_eq!(harness.state().calendar().weeks().weeks(), 4);
}

#[rstest::rstest]
#[case::stored("day", "8", "Montag, 14. Dezember 2026", 8.0)]
#[case::garbage("fortnight", "lots", "Montag, 14. Dezember 2026", 14.0)]
fn stored_settings_open_the_calendar_in_their_mode_and_zoom(
    #[case] mode: &str,
    #[case] hours: &str,
    #[case] label: &str,
    #[case] span: f32,
) {
    let mut storage = MemoryStorage::default();
    storage.set_string("overview_mode", mode.to_owned());
    storage.set_string("overview_hours", hours.to_owned());

    let (harness, _worker) = app_with(Settings::load(Some(&storage)));

    harness.get_by_label(label);
    assert_eq!(harness.state().calendar().span().hours(), span);
}
