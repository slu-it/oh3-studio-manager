//! The Overview and the studio pages each keep their own mode and zoom and share the date.

use super::app::{app, app_with, watched, week_of};
use super::drag::{dragging, point};
use super::*;
use crate::app::OH3App;
use crate::test_support::click_sidebar;
use eframe::App as _;
use oh3_core::Page;
use oh3_ui::settings::Settings;
use oh3_ui::store::StoreCommand;
use oh3_ui::test_support::MemoryStorage;
use oh3_ui::test_support::press_and_move;

const DAY_LABEL: &str = "Montag, 14. Dezember 2026";
const WEEK_LABEL: &str = "KW 51 · 14.–20. Dez. 2026";
const MONTH_LABEL: &str = "Dezember 2026";

fn to_studio(harness: &mut Harness<'static, OH3App>, name: &str) {
    click_sidebar(harness, "Studios");
    click_sidebar(harness, name);
}

fn to_overview(harness: &mut Harness<'static, OH3App>) {
    click_sidebar(harness, "Übersicht");
}

#[test]
fn the_overview_opens_in_day_and_a_studio_page_in_week_each_with_14_hours() {
    let (mut harness, _worker) = app_with(Settings::default());
    harness.get_by_label(DAY_LABEL);

    to_studio(&mut harness, "A");

    harness.get_by_label(WEEK_LABEL);
    assert_eq!(harness.state().calendar().mode(), CalendarMode::Day);
    assert_eq!(harness.state().studio_calendar().mode(), CalendarMode::Week);
    assert_eq!(harness.state().calendar().span().hours(), 14.0);
    assert_eq!(harness.state().studio_calendar().span().hours(), 14.0);
}

#[rstest::rstest]
fn a_change_of_mode_and_zoom_stays_on_its_page(#[values(true, false)] on_overview: bool) {
    let (mut harness, _worker) = app_with(Settings::default());
    if !on_overview {
        to_studio(&mut harness, "A");
    }
    click(&mut harness, "Monat");
    click(&mut harness, "Vergrößern");
    click(&mut harness, "Vergrößern");
    click(&mut harness, "Tag");
    click(&mut harness, "Vergrößern");

    let mut storage = MemoryStorage::default();
    harness.state_mut().save(&mut storage);
    let saved = Settings::load(Some(&storage));

    let (changed, kept, defaults) = if on_overview {
        (saved.overview, saved.studio, Settings::default().studio)
    } else {
        (saved.studio, saved.overview, Settings::default().overview)
    };
    assert_eq!(changed.mode, CalendarMode::Day);
    assert_eq!(changed.weeks.weeks(), 4);
    assert!(changed.span.hours() < 14.0, "{:?}", changed.span);
    assert_eq!(kept, defaults);
}

#[test]
fn a_second_studio_page_shows_the_mode_of_the_first() {
    let (mut harness, _worker) = app_with(Settings::default());
    to_studio(&mut harness, "A");
    click(&mut harness, "Monat");

    to_studio(&mut harness, "B");

    harness.get_by_label(MONTH_LABEL);
    assert_eq!(harness.state().studio_calendar().mode(), CalendarMode::Month);
}

#[rstest::rstest]
#[case::next("Weiter", date(2026, 12, 15))]
#[case::previous("Zurück", date(2026, 12, 13))]
fn the_date_follows_from_the_overview_to_a_studio_and_back(#[case] button: &str, #[case] day: Date) {
    let (mut harness, _worker) = app_with(Settings::default());
    click(&mut harness, button);
    assert_eq!(harness.state().calendar().date(), day);

    to_studio(&mut harness, "A");
    assert_eq!(harness.state().studio_calendar().date(), day);
    click(&mut harness, button);
    let two_days = harness.state().studio_calendar().date();
    assert_ne!(two_days, day);

    to_overview(&mut harness);
    assert_eq!(harness.state().calendar().date(), two_days);
}

#[test]
fn today_on_a_studio_page_is_todays_date_on_the_overview() {
    let (mut harness, _worker) = app_with(Settings::default());
    click(&mut harness, "Weiter");
    to_studio(&mut harness, "A");
    click(&mut harness, "Heute");
    assert_eq!(harness.state().studio_calendar().date(), TODAY);

    to_overview(&mut harness);

    assert_eq!(harness.state().calendar().date(), TODAY);
    harness.get_by_label(DAY_LABEL);
}

#[rstest::rstest]
#[case::overview_to_a_studio(Page::Overview, Page::Studio(oh3_ui::test_support::id(1)))]
#[case::overview_to_a_page_without_a_calendar(Page::Overview, Page::Studios)]
#[case::studio_to_a_page_without_a_calendar(Page::Studio(oh3_ui::test_support::id(1)), Page::Studios)]
#[case::studio_to_the_overview(Page::Studio(oh3_ui::test_support::id(1)), Page::Overview)]
fn leaving_a_page_and_coming_back_scrolls_it_to_nine_again(#[case] start: Page, #[case] other: Page) {
    let (mut harness, _worker) = app();
    harness.state_mut().go(start);
    harness.run();
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    wheel(&mut harness, monday.center() + vec2(0.0, 200.0), -600.0);
    let nine = 9.0 * harness.state().shown_calendar().hour_height();
    assert!(harness.state().shown_calendar().offset() < nine - 50.0);

    harness.state_mut().go(other);
    harness.run();
    harness.state_mut().go(start);
    harness.run();

    let offset = harness.state().shown_calendar().offset();
    assert!((offset - nine).abs() < 0.5, "{offset} {nine}");
}

#[test]
fn a_drag_in_progress_is_over_after_the_app_switches_pages() {
    let (mut harness, _worker) = app();
    let from = point(&harness, "Mo 14.12.", "14:00");
    press_and_move(&mut harness, from, from + vec2(0.0, 60.0));
    assert!(dragging(&harness), "no drag to end");

    harness.state_mut().go(Page::Studio(oh3_ui::test_support::id(1)));
    harness.run();
    harness.state_mut().go(Page::Overview);
    harness.run();

    assert!(!dragging(&harness), "the drag came back");
}

#[test]
fn each_page_switch_sends_exactly_one_watch() {
    let (mut harness, worker) = app_with(Settings::default());
    worker.commands();

    to_studio(&mut harness, "A");
    assert_eq!(watched(&worker), [Some(week_of(TODAY))]);

    to_overview(&mut harness);
    let day = super::app::day_of(TODAY);
    assert_eq!(watched(&worker), [Some(day)]);
    // Frames without a switch send nothing.
    harness.run();
    assert!(
        !worker
            .commands()
            .iter()
            .any(|command| matches!(command, StoreCommand::Watch(_)))
    );
}

#[test]
fn the_settings_to_save_hold_both_sets() {
    let (mut harness, _worker) = app_with(Settings::default());
    click(&mut harness, "Monat");
    to_studio(&mut harness, "A");
    click(&mut harness, "Tag");
    let mut storage = MemoryStorage::default();

    harness.state_mut().save(&mut storage);

    let saved = Settings::load(Some(&storage));
    assert_eq!(saved.overview.mode, CalendarMode::Month);
    assert_eq!(saved.studio.mode, CalendarMode::Day);
}
