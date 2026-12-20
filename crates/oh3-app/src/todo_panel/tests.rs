//! The to-do panel: the cards' accessible names, and the panel on the Overview of the whole app, on Wednesday 16
//! December 2026, 12:00 in Berlin.

use super::*;
use crate::app::OH3App;
use crate::app::todo_lists::TodoLists;
use crate::style::{CARD_PADDING, TODO_STRIP_WIDTH};
use crate::test_support::click_sidebar;
use eframe::{App as _, Storage as _};
use egui::accesskit::Role;
use egui::{Color32, Key, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_phosphor::regular::CARET_LEFT;
use jiff::civil::date;
use oh3_core::BookingStatus::{Confirmed, Editing, Requested};
use oh3_core::{BookingSummary, Language, Page};
use oh3_ui::booking_status;
use oh3_ui::directory::Directory;
use oh3_ui::settings::Settings;
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent};
use oh3_ui::style::SIDEBAR_WIDTH;
use oh3_ui::style::{CARD_CORNER, HIGHLIGHT_CORNER, ICON_HIGHLIGHT_GAP, sidebar_fill};
use oh3_ui::test_support::MemoryStorage;
use oh3_ui::test_support::{
    booked, booking_id, customer, filled, filled_rects, focused_name, has, pointer_button, shapes, with_entry,
};
use rstest::rstest;

mod card;
mod open;
mod sections;
mod strip;

/// The window of the view tests.
const SIZE: egui::Vec2 = vec2(1200.0, 800.0);
/// The Berlin date of [`noon`].
const TODAY: Date = date(2026, 12, 16);
/// The day before [`TODAY`].
const YESTERDAY: Date = date(2026, 12, 15);

/// Wednesday 16 December 2026, 12:00 in Berlin.
fn noon() -> Timestamp {
    "2026-12-16T11:00:00Z".parse().unwrap()
}

/// Anna (1), Bert (2) and the deleted Dora (3).
fn people() -> Vec<oh3_core::Customer> {
    let mut gone = customer(3, "Dora Gone", "", "");
    gone.archived = true;
    vec![
        customer(1, "Anna Weber", "", ""),
        customer(2, "Bert Braun", "", ""),
        gone,
    ]
}

/// The app in German on the Overview at [`noon`] with `settings`, [`people`] and `bookings` confirmed.
fn app_with(settings: Settings, bookings: Vec<BookingSummary>) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store)
        .with_clock(noon)
        .with_settings(settings, Language::German);
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Customers(people()));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();
    worker.commands();
    (harness, worker)
}

/// [`app_with`] the default settings: the panel open.
fn app(bookings: Vec<BookingSummary>) -> (Harness<'static, OH3App>, FakeWorker) {
    app_with(Settings::default(), bookings)
}

/// The paid booking 9 of Anna today.
fn paid() -> BookingSummary {
    let mut summary = booked(9, 1, TODAY, Confirmed, "Bezahlt", "");
    summary.booking.paid = true;
    summary
}

/// Anna's "Später" today from 14:00 (2), Bert's "Früher" today from 10:00 (1), Dora's untitled request of yesterday
/// (3) and [`paid`].
fn three_unpaid() -> Vec<BookingSummary> {
    vec![
        with_entry(booked(2, 1, TODAY, Confirmed, "Später", ""), 1, 14, 15),
        with_entry(booked(EARLIER_ID, 2, TODAY, Confirmed, "Früher", ""), 1, 10, 11),
        booked(3, 3, YESTERDAY, Requested, "", ""),
        paid(),
    ]
}

/// Bert's paid booking 8 of yesterday in editing, "Nachlauf": in the list of editing only.
fn in_editing() -> BookingSummary {
    let mut summary = booked(EDITING_ID, 2, YESTERDAY, Editing, "Nachlauf", "");
    summary.booking.paid = true;
    summary
}

/// The id of [`in_editing`] and its card's name: a day before today, and no ", Überfällig".
const EDITING_ID: u128 = 8;
const IN_EDITING: &str = "Nachbearbeitung, Di., 15.12.2026, Bert Braun, Nachlauf";

/// The id of Bert's "Früher": the cards are listed 3, 1, 2, in neither id order.
const EARLIER_ID: u128 = 1;
const LATER: &str = "Bestätigt, Mi., 16.12.2026, Anna Weber, Später";
const EARLIER: &str = "Bestätigt, Mi., 16.12.2026, Bert Braun, Früher";
const OVERDUE: &str = "Angefragt, Di., 15.12.2026, Dora Gone (gelöscht), Überfällig";

/// The buttons in the right `SIDEBAR_WIDTH` points of the window but the panel's toggle, top to bottom: the cards.
fn cards(harness: &Harness<'static, OH3App>) -> Vec<(String, Rect)> {
    let mut cards: Vec<(String, Rect)> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().x > SIZE.x - SIDEBAR_WIDTH)
        .map(|node| (node.accesskit_node().label().unwrap_or_default(), node.rect()))
        .filter(|(name, _)| !name.starts_with("Zu erledigen"))
        .collect();
    cards.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    cards
}

/// The cards' names, top to bottom.
fn card_names(harness: &Harness<'static, OH3App>) -> Vec<String> {
    cards(harness).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn the_overview_shows_the_title_and_the_unpaid_bookings_earliest_first_and_the_bookings_page_does_not() {
    let (mut harness, _worker) = app(three_unpaid());

    assert!(has(&harness, "Zu erledigen"), "no title");
    assert_eq!(card_names(&harness), [OVERDUE, EARLIER, LATER]);

    click_sidebar(&mut harness, "Buchungen");

    assert!(!has(&harness, "Zu erledigen"), "the title is on the Bookings page");
    for card in [OVERDUE, EARLIER, LATER] {
        assert!(!has(&harness, card), "{card} is on the Bookings page");
    }
}

/// Tuesday, 1 June 2027.
const DAY: Date = date(2027, 6, 1);

/// Anna (1) and the deleted Dora (2), with Anna's booking 1 on [`DAY`] and Dora's booking 2.
fn directory() -> Directory {
    let mut gone = customer(2, "Dora Gone", "", "");
    gone.archived = true;
    Directory::of(
        vec![customer(1, "Anna Weber", "", ""), gone],
        vec![
            booked(1, 1, DAY, Confirmed, "Shooting", ""),
            booked(2, 2, DAY, Requested, "", ""),
        ],
    )
}

#[rstest]
#[case::with_title_overdue(
    "de",
    1,
    date(2027, 6, 2),
    Section::Unpaid,
    "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting, Überfällig"
)]
#[case::with_title_today("de", 1, DAY, Section::Unpaid, "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting")]
#[case::deleted_customer_without_title("de", 2, DAY, Section::Unpaid, "Angefragt, Di., 1.6.2027, Dora Gone (gelöscht)")]
#[case::english_overdue(
    "en",
    2,
    date(2027, 7, 1),
    Section::Unpaid,
    "Requested, Tue 1 Jun 2027, Dora Gone (deleted), Overdue"
)]
#[case::english_with_title(
    "en",
    1,
    date(2027, 5, 31),
    Section::Unpaid,
    "Confirmed, Tue 1 Jun 2027, Anna Weber, Shooting"
)]
// An unpaid booking whose day is over, in the list of editing: never overdue there.
#[case::past_and_unpaid_in_editing(
    "de",
    1,
    date(2027, 6, 2),
    Section::Editing,
    "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting"
)]
fn a_card_is_named_by_status_day_customer_title_and_overdue(
    #[case] locale: &str,
    #[case] booking: u128,
    #[case] today: Date,
    #[case] section: Section,
    #[case] expected: &str,
) {
    // nextest runs every test in its own process, so the global locale cannot leak into other tests.
    rust_i18n::set_locale(locale);
    let directory = directory();
    let summary = directory.booking(oh3_ui::test_support::booking_id(booking)).unwrap();

    assert_eq!(card_name(summary, &directory, today, section), expected);
}

/// The rects painted in the sidebar's shade: the sidebar's and the panel's, left to right.
fn shaded(harness: &Harness<'static, OH3App>) -> Vec<Rect> {
    let fill = sidebar_fill(&harness.ctx.global_style().visuals);
    let mut found = filled_rects(harness, fill);
    found.sort_by(|a, b| a.left().total_cmp(&b.left()));
    found
}

#[rstest]
#[case::open(true, SIDEBAR_WIDTH)]
#[case::collapsed(false, TODO_STRIP_WIDTH)]
fn the_panel_takes_its_width_at_the_right_of_the_window_over_its_full_height(#[case] open: bool, #[case] width: f32) {
    let settings = Settings {
        todo_open: open,
        ..Settings::default()
    };
    let (harness, _worker) = app_with(settings, three_unpaid());

    let found = shaded(&harness);
    assert_eq!(found.len(), 2, "{found:?}");
    let (sidebar, panel) = (found[0], found[1]);
    // kittest's margin around the app, on every side.
    let margin = sidebar.left();
    // The separator line between a side panel and the page, outside the shade.
    let line = SIDEBAR_WIDTH - sidebar.width();
    assert_eq!(
        (panel.left() - line, panel.right()),
        (SIZE.x - margin - width, SIZE.x - margin)
    );
    assert_eq!((panel.top(), panel.bottom()), (sidebar.top(), sidebar.bottom()));
    assert_eq!(panel.bottom(), SIZE.y - margin);
}

/// Presses `key` without letting it go and runs that one frame; `repeat`: egui's press of a key that is already down.
fn key_down(harness: &mut Harness<'static, OH3App>, key: Key, repeat: bool) {
    harness.event(egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
}

#[test]
fn the_panel_says_all_bookings_are_paid_when_none_is_unpaid() {
    let (harness, _worker) = app(vec![paid()]);

    assert!(has(&harness, "Alle Buchungen sind bezahlt"), "no text");
    assert_eq!(card_names(&harness), Vec::<String>::new());
}

/// The texts painted as exactly `text` in the panel in the last frame: where, and in which colour.
fn painted_in_panel(harness: &Harness<'static, OH3App>, text: &str) -> Vec<(Rect, Color32)> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text && shape.pos.x > SIZE.x - SIDEBAR_WIDTH => {
                let section = shape.galley.job.sections.first().map(|section| section.format.color);
                let color = match section {
                    Some(color) if color != Color32::PLACEHOLDER => color,
                    _ => shape.fallback_color,
                };
                Some((shape.galley.rect.translate(shape.pos.to_vec2()), color))
            }
            _ => None,
        })
        .collect()
}

/// The colours the text `text` was painted in, in the panel.
fn colours_in_panel(harness: &Harness<'static, OH3App>, text: &str) -> Vec<Color32> {
    painted_in_panel(harness, text)
        .into_iter()
        .map(|(_, color)| color)
        .collect()
}

#[test]
fn the_day_of_an_overdue_card_is_in_the_warning_colour_and_todays_in_the_text_colour() {
    let (harness, _worker) = app(three_unpaid());

    let visuals = harness.ctx.global_style().visuals.clone();
    assert_ne!(visuals.warn_fg_color, visuals.text_color(), "setup");
    assert_eq!(colours_in_panel(&harness, "Di., 15.12.2026"), [visuals.warn_fg_color]);
    assert_eq!(
        colours_in_panel(&harness, "Mi., 16.12.2026"),
        [visuals.text_color(), visuals.text_color()]
    );
    assert_eq!(
        colours_in_panel(&harness, "Dora Gone (gelöscht)"),
        [visuals.text_color()]
    );
}

#[test]
fn a_long_customer_name_is_cut_inside_its_card() {
    let name = "Maximiliane Sophie Charlotte von Hohenzollern-Sigmaringen";
    let mut people = people();
    people.push(customer(4, name, "", ""));
    let (mut harness, worker) = app(vec![booked(1, 4, TODAY, Confirmed, "", "")]);
    worker.emit(StoreEvent::Customers(people));
    harness.run();

    let card = cards(&harness)[0].1;
    let found: Vec<(Rect, bool)> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == name => {
                Some((shape.galley.rect.translate(shape.pos.to_vec2()), shape.galley.elided))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let (text, elided) = found[0];
    assert!(elided, "not cut");
    assert!(text.right() <= card.right() - CARD_PADDING, "{text:?} in {card:?}");
    assert!(text.left() >= card.left() + CARD_PADDING, "{text:?} in {card:?}");
}

#[test]
fn a_card_without_a_title_is_shorter_by_the_title_line() {
    let (harness, _worker) = app(three_unpaid());

    let cards = cards(&harness);
    let (untitled, titled) = (cards[0].1, cards[1].1);
    assert_eq!(cards[0].0, OVERDUE, "setup");
    let (title, _) = painted_in_panel(&harness, "Früher")[0];
    assert_eq!(titled.height() - untitled.height(), title.height() + LINE_GAP);
}

#[test]
fn a_booking_marked_paid_loses_its_card() {
    let (mut harness, worker) = app(three_unpaid());

    let mut bookings = three_unpaid();
    bookings[1].booking.paid = true;
    assert_eq!(bookings[1].booking.id, booking_id(EARLIER_ID), "setup");
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();

    assert_eq!(card_names(&harness), [OVERDUE, LATER]);
}

#[test]
fn the_panel_asks_for_a_frame_at_the_next_full_minute() {
    let directory = Directory::default();
    let mut open = true;
    let mut harness = Harness::builder()
        .with_context_setup(oh3_ui::style::apply)
        .build_ui(move |ui| {
            let now = "2026-12-16T11:00:15Z".parse().unwrap();
            show(ui, &TodoLists::default(), &directory, now, &mut open);
        });
    harness.run();

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert_eq!(delay, std::time::Duration::from_secs(45));
}

/// The rects filled with `fill` in the panel in the last frame, top to bottom, with their corner radii.
fn filled_in_panel(harness: &Harness<'static, OH3App>, fill: Color32) -> Vec<(Rect, egui::CornerRadius)> {
    let mut found: Vec<_> = filled(harness, fill)
        .into_iter()
        .filter(|(rect, _)| rect.left() > SIZE.x - SIDEBAR_WIDTH)
        .collect();
    found.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    found
}

/// The rects outlined in `stroke` in the last frame.
fn outlined(harness: &Harness<'static, OH3App>, stroke: egui::Stroke) -> Vec<Rect> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) if rect.stroke == stroke => Some(rect.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn the_cards_have_the_pages_colour_and_a_focused_or_hovered_card_a_highlight_the_focused_one_a_ring() {
    let (mut harness, _worker) = app(three_unpaid());
    let visuals = harness.ctx.global_style().visuals.clone();
    let rects: Vec<Rect> = cards(&harness).into_iter().map(|(_, rect)| rect).collect();
    let corner = egui::CornerRadius::from(CARD_CORNER);
    assert_eq!(
        filled_in_panel(&harness, visuals.panel_fill),
        rects.iter().map(|rect| (*rect, corner)).collect::<Vec<_>>()
    );

    harness.get_by_role_and_label(Role::Button, EARLIER).focus();
    harness.hover_at(rects[2].center());
    harness.run();

    let widgets = &visuals.widgets;
    assert_eq!(filled_in_panel(&harness, visuals.panel_fill), [(rects[0], corner)]);
    assert_eq!(
        filled_in_panel(&harness, widgets.active.weak_bg_fill),
        [(rects[1], corner)]
    );
    assert_eq!(
        filled_in_panel(&harness, widgets.hovered.weak_bg_fill),
        [(rects[2], corner)]
    );
    assert_eq!(outlined(&harness, visuals.selection.stroke), [rects[1]]);
}

#[test]
fn only_the_cards_in_view_and_near_it_are_drawn_and_heard() {
    let bookings = (1..=28)
        .map(|day: i8| {
            booked(
                u128::try_from(day).unwrap(),
                1,
                date(2027, 1, day),
                Confirmed,
                "Shooting",
                "",
            )
        })
        .collect();
    let (harness, _worker) = app(bookings);

    let cards = cards(&harness);
    assert_eq!(cards[0].0, "Bestätigt, Fr., 1.1.2027, Anna Weber, Shooting");
    assert!(cards.len() < 15, "{cards:?}");
    // The cards below the view within two card heights are there for Tab to move to: 84-pt cards 92 pt apart, two of
    // them start within 168 pt below the view, which ends a gap above the second half.
    let view_bottom = painted_in_panel(&harness, "Nachbearbeitung")[0].0.top() - crate::style::TODO_SECTION_GAP;
    let below: Vec<Rect> = cards
        .iter()
        .map(|(_, rect)| *rect)
        .filter(|rect| rect.top() > view_bottom)
        .collect();
    assert_eq!(cards[0].1.height(), 84.0, "setup");
    assert_eq!(below.len(), 2, "{below:?}");
    assert_eq!(
        painted_in_panel(&harness, "Do., 28.1.2027"),
        [],
        "the last card was painted"
    );
}
