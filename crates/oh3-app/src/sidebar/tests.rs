//! Unit tests of the sidebar's logic and view tests of the sidebar with the pages, on the whole app.

use super::*;
use crate::app::OH3App;
use crate::style::SUB_ROW_HEIGHT;
use crate::test_support::{click_sidebar, harness_with, sidebar_button, sidebar_buttons};
use egui::Shape;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_ui::store::{FakeWorker, StoreEvent};
use oh3_ui::style::{ROW_HEIGHT, SIDEBAR_WIDTH};
use oh3_ui::test_support::{booking, booking_id, customer_id, heading, id, shapes, studio};
use rstest::rstest;

#[rstest]
#[case::collapsed(false, CARET_RIGHT, "Studios aufklappen")]
#[case::expanded(true, CARET_DOWN, "Studios zuklappen")]
fn the_chevron_points_down_while_expanded(#[case] expanded: bool, #[case] icon: &str, #[case] name: &str) {
    rust_i18n::set_locale("de");

    assert_eq!(chevron(expanded, "Studios"), (icon, name.to_owned()));
}

#[rstest]
#[case::overview(Page::Overview, None, Row::Overview)]
#[case::overview_with_studios_open(Page::Overview, Some(Section::Studios), Row::Overview)]
#[case::bookings(Page::Bookings, None, Row::Bookings)]
#[case::bookings_with_studios_open(Page::Bookings, Some(Section::Studios), Row::Bookings)]
#[case::a_booking(Page::Booking(booking_id(3)), None, Row::Bookings)]
#[case::a_booking_with_studios_open(Page::Booking(booking_id(3)), Some(Section::Studios), Row::Bookings)]
#[case::customers(Page::Customers, None, Row::Customers)]
#[case::customers_with_studios_open(Page::Customers, Some(Section::Studios), Row::Customers)]
#[case::a_customer(Page::Customer(customer_id(3)), None, Row::Customers)]
#[case::a_customer_with_studios_open(Page::Customer(customer_id(3)), Some(Section::Studios), Row::Customers)]
#[case::studios(Page::Studios, Some(Section::Studios), Row::Studios)]
#[case::studios_collapsed(Page::Studios, None, Row::Studios)]
#[case::studio(Page::Studio(id(3)), Some(Section::Studios), Row::Studio(id(3)))]
#[case::studio_collapsed(Page::Studio(id(3)), None, Row::Studios)]
#[case::studio_other_open(Page::Studio(id(3)), Some(Section::Configuration), Row::Studios)]
#[case::tab(
    Page::Configuration(ConfigTab::Display),
    Some(Section::Configuration),
    Row::Tab(ConfigTab::Display)
)]
#[case::entry_types_tab(
    Page::Configuration(ConfigTab::EntryTypes),
    Some(Section::Configuration),
    Row::Tab(ConfigTab::EntryTypes)
)]
#[case::planning_tab(
    Page::Configuration(ConfigTab::Planning),
    Some(Section::Configuration),
    Row::Tab(ConfigTab::Planning)
)]
#[case::tab_collapsed(Page::Configuration(ConfigTab::Display), None, Row::Configuration)]
#[case::tab_other_open(Page::Configuration(ConfigTab::Display), Some(Section::Studios), Row::Configuration)]
fn the_open_pages_row_is_highlighted_or_its_section_while_collapsed(
    #[case] page: Page,
    #[case] expanded: Option<Section>,
    #[case] row: Row,
) {
    let mut nav = Navigation::default();
    // From the table: a booking opened from the Overview highlights the Overview (below).
    nav.go(Page::Bookings);
    nav.go(page);
    if nav.expanded() != expanded {
        nav.toggle(expanded.or(nav.expanded()).unwrap());
    }
    assert_eq!(nav.expanded(), expanded, "setup");

    assert_eq!(highlighted(&nav), row);
}

#[rstest]
#[case::from_the_overview(Page::Overview, Row::Overview)]
#[case::from_the_table(Page::Bookings, Row::Bookings)]
#[case::from_the_customers(Page::Customers, Row::Bookings)]
#[case::from_a_customer(Page::Customer(customer_id(4)), Row::Customers)]
fn a_bookings_page_highlights_the_row_of_its_way_back(#[case] from: Page, #[case] row: Row) {
    let mut nav = Navigation::default();
    nav.go(from);
    nav.go(Page::Booking(booking_id(3)));

    assert_eq!(highlighted(&nav), row);
}

#[test]
fn a_bookings_page_whose_customer_origin_is_gone_highlights_the_customers() {
    let mut nav = Navigation::default();
    nav.go(Page::Customer(customer_id(4)));
    nav.go(Page::Booking(booking_id(3)));
    nav.customers_changed(&[]);
    assert_eq!(nav.back(), Page::Customers, "setup");

    assert_eq!(highlighted(&nav), Row::Customers);
}

/// [`harness_with`] the studios A (1) and B (2).
pub(super) fn harness(locale: &str) -> (Harness<'static, OH3App>, FakeWorker) {
    harness_with(locale, vec![studio(1, "A"), studio(2, "B")])
}

/// The German app with `studios` confirmed and the Studios page open, so its submenu shows them.
pub(super) fn studios_open(studios: Vec<Studio>) -> Harness<'static, OH3App> {
    let (mut harness, _worker) = harness_with("de", studios);
    click_sidebar(&mut harness, "Studios");
    harness
}

/// A studio named A (1) and one with the longest name allowed (2), and that name.
pub(super) fn a_and_long() -> (Vec<Studio>, String) {
    let long = "W".repeat(oh3_core::MAX_NAME_CHARS);
    (vec![studio(1, "A"), studio(2, &long)], long)
}

pub(super) fn has_label(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

pub(super) fn has_button(harness: &Harness<'static, OH3App>, label: &str) -> bool {
    !sidebar_buttons(harness, label).is_empty()
}

pub(super) fn toggled(harness: &Harness<'static, OH3App>, label: &str) -> Option<Toggled> {
    sidebar_button(harness, label).accesskit_node().toggled()
}

#[test]
fn startup_shows_the_overview_and_five_entries_of_which_two_are_collapsed() {
    let (harness, _worker) = harness("de");

    assert_eq!(heading(&harness), "Übersicht");
    for label in ["Übersicht", "Buchungen", "Kunden", "Studios", "Einstellungen"] {
        assert!(has_button(&harness, label), "{label}");
    }
    assert!(!has_button(&harness, "A"));
    assert!(!has_button(&harness, "Darstellung"));
    assert!(!has_button(&harness, "Übersicht aufklappen"), "Overview has no chevron");
    assert!(!has_button(&harness, "Kunden aufklappen"), "Customers has no chevron");
    assert!(!has_button(&harness, "Buchungen aufklappen"), "Bookings has no chevron");
}

#[test]
fn the_bookings_row_sits_between_the_overview_and_customers_and_is_a_row_like_the_overview() {
    let (harness, _worker) = harness("de");

    let tops = ["Übersicht", "Buchungen", "Kunden", "Studios"].map(|label| rect(&harness, label));
    for pair in tops.windows(2) {
        assert_eq!(pair[1].top() - pair[0].top(), ROW_HEIGHT, "{pair:?}");
    }
    assert_eq!(tops[1].height(), ROW_HEIGHT);
}

#[test]
fn the_bookings_row_opens_its_page_and_is_the_only_selected_row() {
    let (mut harness, _worker) = harness("de");

    click_sidebar(&mut harness, "Buchungen");

    assert_eq!(heading(&harness), "Buchungen");
    assert_eq!(
        ["Übersicht", "Buchungen", "Kunden", "Studios", "Einstellungen"].map(|label| toggled(&harness, label)),
        [false, true, false, false, false].map(|on| Some(if on { Toggled::True } else { Toggled::False }))
    );
}

#[test]
fn the_bookings_row_collapses_the_open_submenu() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");
    assert!(has_button(&harness, "A"), "setup: the Studios submenu is open");

    click_sidebar(&mut harness, "Buchungen");

    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Studios aufklappen"));
}

#[test]
fn the_bookings_row_is_english_with_locale_en() {
    let (mut harness, _worker) = harness("en");

    click_sidebar(&mut harness, "Bookings");

    assert_eq!(heading(&harness), "Bookings");
}

#[test]
fn the_customers_row_sits_between_bookings_and_studios_and_is_a_row_like_the_overview() {
    let (harness, _worker) = harness("de");

    let (bookings, customers, studios) = (
        rect(&harness, "Buchungen"),
        rect(&harness, "Kunden"),
        rect(&harness, "Studios"),
    );
    assert_eq!(
        (customers.top() - bookings.top(), customers.height()),
        (ROW_HEIGHT, ROW_HEIGHT)
    );
    assert_eq!(studios.top() - customers.top(), ROW_HEIGHT);
}

#[test]
fn the_customers_row_opens_its_page_and_is_the_only_selected_row() {
    let (mut harness, _worker) = harness("de");

    click_sidebar(&mut harness, "Kunden");

    assert_eq!(heading(&harness), "Kunden");
    assert_eq!(
        ["Übersicht", "Buchungen", "Kunden", "Studios", "Einstellungen"].map(|label| toggled(&harness, label)),
        [false, false, true, false, false].map(|on| Some(if on { Toggled::True } else { Toggled::False }))
    );
}

#[test]
fn the_customers_row_collapses_the_open_submenu() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");
    assert!(has_button(&harness, "A"), "setup: the Studios submenu is open");

    click_sidebar(&mut harness, "Kunden");

    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Studios aufklappen"));
}

#[test]
fn the_customers_row_is_english_with_locale_en() {
    let (mut harness, _worker) = harness("en");

    click_sidebar(&mut harness, "Customers");

    assert_eq!(heading(&harness), "Customers");
}

#[test]
fn a_section_label_opens_its_page_and_only_its_submenu() {
    let (mut harness, _worker) = harness("de");

    click_sidebar(&mut harness, "Studios");
    assert_eq!(heading(&harness), "Studios");
    assert!(has_button(&harness, "A") && has_button(&harness, "B"));

    click_sidebar(&mut harness, "Einstellungen");
    assert_eq!(heading(&harness), "Einstellungen");
    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Darstellung"));
}

#[test]
fn the_overview_collapses_the_open_submenu() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");

    click_sidebar(&mut harness, "Übersicht");

    assert_eq!(heading(&harness), "Übersicht");
    assert!(!has_button(&harness, "A"));
}

#[test]
fn the_chevron_toggles_its_submenu_without_navigating() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");

    click_sidebar(&mut harness, "Einstellungen aufklappen");
    assert!(has_button(&harness, "Darstellung"));
    assert!(!has_button(&harness, "A"));
    assert!(has_button(&harness, "Studios aufklappen"));
    assert_eq!(heading(&harness), "Studios");

    click_sidebar(&mut harness, "Einstellungen zuklappen");
    assert!(!has_button(&harness, "Darstellung"));
    assert_eq!(heading(&harness), "Studios");
}

#[test]
fn studio_rows_follow_the_confirmed_order() {
    let harness = studios_open(vec![studio(2, "B"), studio(1, "A")]);

    let (b, a) = (rect(&harness, "B"), rect(&harness, "A"));
    assert!(b.bottom() <= a.top(), "B {b:?} not above A {a:?}");
}

/// Gives the button labelled `label` keyboard focus and presses `key`.
fn press_on(harness: &mut Harness<'static, OH3App>, label: &str, key: egui::Key) {
    sidebar_button(harness, label).focus();
    harness.run();
    harness.key_press(key);
    harness.run();
}

#[rstest]
#[case::enter(egui::Key::Enter)]
#[case::space(egui::Key::Space)]
fn the_focused_row_and_chevron_react_to_the_key(#[case] key: egui::Key) {
    let (mut harness, _worker) = harness("de");

    press_on(&mut harness, "Studios", key);
    assert_eq!(heading(&harness), "Studios");

    press_on(&mut harness, "Einstellungen aufklappen", key);
    assert!(has_button(&harness, "Darstellung"));
}

#[test]
fn a_studio_row_opens_its_detail_page_and_is_the_only_selected_row() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Studios");

    click_sidebar(&mut harness, "B");

    assert_eq!(heading(&harness), "B");
    assert_eq!(
        ["Übersicht", "Studios", "A", "B", "Einstellungen"].map(|label| toggled(&harness, label)),
        [false, false, false, true, false].map(|on| Some(if on { Toggled::True } else { Toggled::False }))
    );
}

#[test]
fn the_display_row_opens_the_configuration_page_and_is_selected() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Einstellungen aufklappen");

    click_sidebar(&mut harness, "Darstellung");

    assert_eq!(heading(&harness), "Einstellungen");
    assert_eq!(toggled(&harness, "Darstellung"), Some(Toggled::True));
    assert_eq!(toggled(&harness, "Einstellungen"), Some(Toggled::False));
}

#[test]
fn the_configuration_submenu_lists_display_then_entry_types() {
    let (mut harness, _worker) = harness("de");

    click_sidebar(&mut harness, "Einstellungen aufklappen");

    let display = sidebar_button(&harness, "Darstellung").rect();
    let types = sidebar_button(&harness, "Eintragsarten").rect();
    assert_eq!(types.top() - display.top(), SUB_ROW_HEIGHT);
    assert_eq!(types.height(), SUB_ROW_HEIGHT);
}

#[test]
fn the_entry_types_row_opens_that_tab_and_is_the_only_selected_row() {
    let (mut harness, _worker) = harness("de");
    click_sidebar(&mut harness, "Einstellungen aufklappen");

    click_sidebar(&mut harness, "Eintragsarten");

    assert_eq!(heading(&harness), "Einstellungen");
    assert_eq!(toggled(&harness, "Eintragsarten"), Some(Toggled::True));
    assert_eq!(toggled(&harness, "Darstellung"), Some(Toggled::False));
    assert_eq!(toggled(&harness, "Einstellungen"), Some(Toggled::False));
    // The page shows the tab, not the display settings.
    assert!(!has_label(&harness, "Sprache"), "display tab still shown");
}

#[test]
fn the_entry_types_row_is_in_english() {
    let (mut harness, _worker) = harness("en");
    click_sidebar(&mut harness, "Expand Configuration");

    assert!(has_button(&harness, "Entry types"));
}

#[test]
fn a_list_without_the_open_studio_opens_the_studios_page() {
    let (mut harness, worker) = harness("de");
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");

    worker.emit(StoreEvent::Studios(vec![studio(1, "A")]));
    harness.run();

    assert_eq!(heading(&harness), "Studios");
    assert!(!has_button(&harness, "B"));
}

pub(super) fn rect(harness: &Harness<'static, OH3App>, label: &str) -> Rect {
    sidebar_button(harness, label).rect()
}

#[test]
fn the_entries_are_english_with_locale_en() {
    let (mut harness, _worker) = harness("en");

    for label in [
        "Overview",
        "Studios",
        "Configuration",
        "Expand Studios",
        "Expand Configuration",
    ] {
        assert!(has_button(&harness, label), "{label}");
    }
    assert_eq!(heading(&harness), "Overview");

    click_sidebar(&mut harness, "Studios");
    assert!(has_button(&harness, "Collapse Studios"));
}

#[rstest]
#[case::german("de", "Übersicht")]
#[case::english("en", "Overview")]
fn the_overview_row_is_named_by_its_label_and_paints_nothing_else_while_bookings_are_unpaid(
    #[case] locale: &str,
    #[case] name: &str,
) {
    let (mut harness, worker) = harness_with(locale, vec![]);
    let unpaid: Vec<_> = (1..=3).map(|n| booking(n, 1, date(2026, 12, 20))).collect();
    worker.emit(StoreEvent::Bookings(unpaid));
    harness.run();

    let rows: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().x < SIDEBAR_WIDTH)
        .filter(|node| node.accesskit_node().label().is_some_and(|l| l.starts_with(name)))
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].accesskit_node().label().as_deref(), Some(name));
    let row = rows[0].rect();
    let texts: Vec<String> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) if row.contains(text.pos) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, [name]);
}
