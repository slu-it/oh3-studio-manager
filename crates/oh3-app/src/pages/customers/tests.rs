//! View tests of the Customers page, on the whole app.

use crate::app::OH3App;
use crate::test_support::{click_sidebar, content_buttons, week_settings};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingSummary, Customer};
use oh3_ui::store::{FakeWorker, Store, StoreEvent};
use oh3_ui::style::SIDEBAR_WIDTH;
use oh3_ui::test_support::{booked, customer, focused_name, heading, press};

/// A window wide enough for all four columns.
pub(super) const WIDE: egui::Vec2 = vec2(1280.0, 800.0);

pub(super) const ANNA: &str = "Anna Weber, anna@example.com, 0170 111, 0";
pub(super) const BERT: &str = "Bert Braun, bert@example.org, 0";
pub(super) const CLEO: &str = "Cleo Claus, +49 30 5, 0";
pub(super) const AERZTE: &str = "Ärzte Nord, 0";
pub(super) const GONE: &str = "Dora Gone, dora@example.com, 0";

/// Anna, Bert, Cleo, Ärzte Nord and the archived Dora, with ids in this order.
pub(super) fn people() -> Vec<Customer> {
    let mut gone = customer(5, "Dora Gone", "dora@example.com", "");
    gone.archived = true;
    vec![
        customer(1, "Anna Weber", "anna@example.com", "0170 111"),
        customer(2, "Bert Braun", "bert@example.org", ""),
        customer(3, "Cleo Claus", "", "+49 30 5"),
        customer(4, "Ärzte Nord", "", ""),
        gone,
    ]
}

/// The app on `size` with `customers` confirmed and the Customers page open.
pub(super) fn page_at(
    locale: &str,
    size: egui::Vec2,
    customers: Vec<Customer>,
) -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale(locale);
    let (store, worker) = Store::fake();
    let app = OH3App::with_store(store).with_settings(week_settings(), oh3_core::Language::German);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(oh3_ui::style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app);
    worker.emit(StoreEvent::Customers(customers));
    harness.run();
    click_sidebar(&mut harness, if locale == "de" { "Kunden" } else { "Customers" });
    worker.commands();
    (harness, worker)
}

pub(super) fn page(customers: Vec<Customer>) -> (Harness<'static, OH3App>, FakeWorker) {
    page_at("de", WIDE, customers)
}

/// Which of the `labels` are buttons in the content area, top to bottom.
pub(super) fn shown(harness: &Harness<'static, OH3App>, labels: &[&str]) -> Vec<String> {
    let mut found: Vec<(f32, String)> = labels
        .iter()
        .flat_map(|label| {
            content_buttons(harness, label)
                .into_iter()
                .map(move |node| (node.rect().top(), (*label).to_owned()))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

/// All five rows' names, to ask which of them show.
pub(super) const ALL: [&str; 5] = [ANNA, BERT, CLEO, AERZTE, GONE];

pub(super) fn search<'h>(harness: &'h Harness<'static, OH3App>) -> egui_kittest::Node<'h> {
    harness.get_by_role(Role::TextInput)
}

pub(super) fn type_in_search(harness: &mut Harness<'static, OH3App>, text: &str) {
    search(harness).focus();
    harness.run();
    search(harness).type_text(text);
    harness.run();
}

fn search_text(harness: &Harness<'static, OH3App>) -> String {
    search(harness).value().unwrap_or_default()
}

/// The hint of the search field, as a screen reader gets it.
fn hint(harness: &Harness<'static, OH3App>) -> Option<String> {
    search(harness).accesskit_node().placeholder().map(str::to_owned)
}

pub(super) fn has_text(harness: &Harness<'static, OH3App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

fn clear_buttons(harness: &Harness<'static, OH3App>, label: &str) -> usize {
    content_buttons(harness, label).len()
}

#[test]
fn the_page_has_its_title_and_the_table_lists_the_customers_by_name_without_the_archived() {
    let (harness, _worker) = page(people());

    assert_eq!(heading(&harness), "Kunden");
    assert_eq!(shown(&harness, &ALL), [ANNA, AERZTE, BERT, CLEO]);
}

#[test]
fn the_table_starts_sorted_by_name_ascending_with_all_four_titles() {
    let (harness, _worker) = page(people());

    let titles = ["Name, aufsteigend sortiert", "E-Mail", "Telefon", "Buchungen"];
    assert_eq!(shown(&harness, &titles), titles);
}

#[test]
fn a_click_on_the_sorted_title_turns_the_order_around_and_one_on_another_title_sorts_by_it() {
    let (mut harness, _worker) = page(people());

    harness
        .get_by_role_and_label(Role::Button, "Name, aufsteigend sortiert")
        .click();
    harness.run();
    assert_eq!(shown(&harness, &ALL), [CLEO, BERT, AERZTE, ANNA], "name descending");
    assert!(has_text(&harness, "Name, absteigend sortiert"));

    harness.get_by_role_and_label(Role::Button, "E-Mail").click();
    harness.run();
    // Cleo and Ärzte Nord have no email: they come last, by id.
    assert_eq!(shown(&harness, &ALL), [ANNA, BERT, CLEO, AERZTE], "email ascending");
}

#[test]
fn the_search_filters_at_every_keystroke() {
    let (mut harness, _worker) = page(people());

    type_in_search(&mut harness, "w");
    assert_eq!(shown(&harness, &ALL), [ANNA], "w");

    harness.get_by_role(Role::TextInput).type_text("eber");
    harness.run();
    assert_eq!(shown(&harness, &ALL), [ANNA], "weber");
    assert_eq!(search_text(&harness), "weber");
}

#[test]
fn the_search_finds_a_phone_number_by_its_digits_however_they_are_grouped() {
    let (mut harness, _worker) = page(people());

    type_in_search(&mut harness, "49 (30)");

    assert_eq!(shown(&harness, &ALL), [CLEO]);
}

#[test]
fn nothing_found_says_so_and_no_customers_at_all_say_that() {
    let (mut harness, _worker) = page(people());
    type_in_search(&mut harness, "zzz");
    assert_eq!(
        (
            has_text(&harness, "Keine Treffer"),
            has_text(&harness, "Noch keine Kunden")
        ),
        (true, false)
    );

    let (harness, _worker) = page(Vec::new());
    assert_eq!(
        (
            has_text(&harness, "Keine Treffer"),
            has_text(&harness, "Noch keine Kunden")
        ),
        (false, true)
    );
}

#[test]
fn only_archived_customers_are_no_customers() {
    let mut gone = customer(1, "Anna", "", "");
    gone.archived = true;

    let (harness, _worker) = page(vec![gone]);

    assert!(has_text(&harness, "Noch keine Kunden"));
}

#[test]
fn the_clear_button_shows_while_there_is_text_and_clears_it_and_keeps_the_focus_in_the_search() {
    let (mut harness, _worker) = page(people());
    assert_eq!(clear_buttons(&harness, "Suche leeren"), 0, "no text, no button");

    type_in_search(&mut harness, "weber");
    assert_eq!(clear_buttons(&harness, "Suche leeren"), 1, "text, one button");
    harness.get_by_role_and_label(Role::Button, "Suche leeren").click();
    harness.run();

    assert_eq!(search_text(&harness), "");
    assert_eq!(shown(&harness, &ALL), [ANNA, AERZTE, BERT, CLEO]);
    assert_eq!(clear_buttons(&harness, "Suche leeren"), 0, "text gone, button gone");
    assert!(
        search(&harness).accesskit_node().is_focused(),
        "focus not in the search"
    );
}

#[test]
fn escape_in_the_search_clears_the_text_and_stays_and_leaves_the_empty_field() {
    let (mut harness, _worker) = page(people());
    type_in_search(&mut harness, "weber");

    press(&mut harness, egui::Key::Escape);
    assert_eq!(search_text(&harness), "", "first Escape clears");
    assert!(search(&harness).accesskit_node().is_focused(), "and stays in the field");

    press(&mut harness, egui::Key::Escape);
    assert!(!search(&harness).accesskit_node().is_focused(), "second Escape leaves");
}

#[test]
fn cmd_f_focuses_the_search() {
    let (mut harness, _worker) = page(people());
    assert!(!search(&harness).accesskit_node().is_focused(), "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    harness.run();

    assert!(search(&harness).accesskit_node().is_focused());
}

#[test]
fn the_search_has_a_hint_in_both_languages() {
    let (harness, _worker) = page(people());
    assert_eq!(hint(&harness).as_deref(), Some("Name, Telefon oder E-Mail suchen"));

    let (harness, _worker) = page_at("en", WIDE, people());
    assert_eq!(hint(&harness).as_deref(), Some("Search name, phone or email"));
}

#[test]
fn search_text_and_sort_survive_a_visit_to_another_page() {
    let (mut harness, _worker) = page(people());
    type_in_search(&mut harness, "an");
    harness
        .get_by_role_and_label(Role::Button, "Name, aufsteigend sortiert")
        .click();
    harness.run();
    let before = shown(&harness, &ALL);
    assert_eq!(before, [ANNA], "setup: only Anna matches an, with email and name");

    click_sidebar(&mut harness, "Studios");
    assert!(!has_text(&harness, "Name, absteigend sortiert"), "setup: away");
    click_sidebar(&mut harness, "Kunden");

    assert_eq!(search_text(&harness), "an");
    assert!(has_text(&harness, "Name, absteigend sortiert"));
    assert_eq!(shown(&harness, &ALL), before);
}

#[test]
fn the_keyboard_focus_stays_with_a_customer_when_rows_move() {
    let (mut harness, worker) = page(people());
    harness.get_by_role_and_label(Role::Button, BERT).focus();
    harness.run();

    worker.emit(StoreEvent::Customers({
        let mut list = people();
        list.push(customer(6, "Aaron", "", ""));
        list
    }));
    harness.run();

    assert_eq!(
        shown(&harness, &["Aaron, 0", ANNA, BERT]),
        ["Aaron, 0", ANNA, BERT],
        "setup: Aaron on top"
    );
    assert_eq!(focused_name(&harness).as_deref(), Some(BERT));
}

#[test]
fn the_rows_are_worked_out_again_only_for_a_new_list_bookings_list_search_or_sort() {
    let (mut harness, worker) = page(people());
    for _ in 0..3 {
        harness.run();
    }
    assert_eq!(harness.state().customers_state().computed(), 1, "three more frames");

    worker.emit(StoreEvent::Customers(people()));
    harness.run();
    assert_eq!(harness.state().customers_state().computed(), 2, "a new list");

    type_in_search(&mut harness, "a");
    assert_eq!(harness.state().customers_state().computed(), 3, "a search");

    harness.get_by_role_and_label(Role::Button, "Telefon").click();
    harness.run();
    assert_eq!(harness.state().customers_state().computed(), 4, "a sort");

    worker.emit(StoreEvent::Bookings(vec![]));
    harness.run();
    assert_eq!(harness.state().customers_state().computed(), 5, "a new bookings list");
}

/// `n` customers "Kunde 000" …
fn many(n: u128) -> Vec<Customer> {
    (0..n)
        .map(|i| customer(i + 1, &format!("Kunde {i:03}"), "", ""))
        .collect()
}

fn scroll(harness: &mut Harness<'static, OH3App>, points: f32) {
    harness.hover_at(egui::pos2(SIDEBAR_WIDTH + 300.0, 400.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);
}

fn first_row(harness: &Harness<'static, OH3App>, n: u128) -> Option<String> {
    let names: Vec<String> = (0..n).map(|i| format!("Kunde {i:03}, 0")).collect();
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    shown(harness, &labels).into_iter().next()
}

#[test]
fn the_scroll_position_survives_a_visit_to_another_page_and_a_new_search_starts_at_the_top() {
    let (mut harness, _worker) = page(many(100));
    scroll(&mut harness, 2400.0);
    let scrolled = first_row(&harness, 100);
    assert_ne!(scrolled.as_deref(), Some("Kunde 000, 0"), "setup: scrolled");

    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "Kunden");
    assert_eq!(first_row(&harness, 100), scrolled, "after the visit");

    type_in_search(&mut harness, "kunde");
    assert_eq!(
        first_row(&harness, 100).as_deref(),
        Some("Kunde 000, 0"),
        "after a search"
    );
}

#[test]
fn a_name_of_a_hundred_wide_characters_is_cut_inside_its_cell_and_the_icons_stay() {
    let long = "W".repeat(100);
    let (harness, _worker) = page(vec![customer(1, &long, "a@example.com", "")]);

    let pencil = harness
        .get_by_role_and_label(Role::Button, &format!("{long} bearbeiten"))
        .rect();
    let row = harness
        .get_by_role_and_label(Role::Button, &format!("{long}, a@example.com, 0"))
        .rect();
    let text_right = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().starts_with('W') => Some(text.visual_bounding_rect().right()),
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    assert!(text_right > f32::MIN, "the name was painted");
    assert!(text_right <= row.right(), "text at {text_right}, row {row:?}");
    assert!(
        row.right() <= pencil.left() + 0.5,
        "row {row:?} reaches into the pencil {pencil:?}"
    );
}

#[test]
fn a_right_to_left_override_in_a_name_does_not_break_the_row() {
    let name = "\u{202E}Anna";
    let (harness, _worker) = page(vec![customer(1, name, "", "")]);

    let row = format!("{name}, 0");
    assert_eq!(shown(&harness, &[&row]), [row]);
    harness.get_by_role_and_label(Role::Button, &format!("{name} löschen"));
}

#[test]
fn five_thousand_customers_draw_only_the_rows_in_view() {
    let (harness, _worker) = page(many(5000));

    let rows = content_buttons(&harness, "Kunde 000, 0").len()
        + (1..30)
            .map(|i| content_buttons(&harness, &format!("Kunde {i:03}, 0")).len())
            .sum::<usize>();
    assert!(rows >= 5, "setup: the first rows show ({rows})");
    let buttons = harness.query_all_by_role(Role::Button).count();
    assert!(buttons < 80, "{buttons} buttons in the tree");
}

/// Anna's bookings: one confirmed, one in editing and one cancelled; Bert's: one done.
fn some_bookings() -> Vec<BookingSummary> {
    use oh3_core::BookingStatus::{Cancelled, Confirmed, Done, Editing};
    let day = jiff::civil::date(2026, 12, 18);
    vec![
        booked(1, 1, day, Confirmed, "", ""),
        booked(2, 1, day, Editing, "", ""),
        booked(3, 1, day, Cancelled, "", ""),
        booked(4, 2, day, Done, "", ""),
    ]
}

#[test]
fn a_row_says_how_many_bookings_the_customer_has_that_are_not_cancelled() {
    let (mut harness, worker) = page(people());
    worker.emit(StoreEvent::Bookings(some_bookings()));
    harness.run();

    assert_eq!(
        shown(
            &harness,
            &[
                "Anna Weber, anna@example.com, 0170 111, 2",
                "Bert Braun, bert@example.org, 1",
                CLEO,
            ]
        ),
        [
            "Anna Weber, anna@example.com, 0170 111, 2",
            "Bert Braun, bert@example.org, 1",
            CLEO
        ]
    );
}

#[test]
fn a_click_on_the_bookings_title_sorts_the_fewest_first_and_a_second_one_the_most() {
    let (mut harness, worker) = page(people());
    worker.emit(StoreEvent::Bookings(some_bookings()));
    harness.run();
    let rows = [
        "Anna Weber, anna@example.com, 0170 111, 2",
        "Bert Braun, bert@example.org, 1",
        CLEO,
        AERZTE,
    ];

    content_buttons(&harness, "Buchungen")[0].click();
    harness.run();
    assert_eq!(
        shown(&harness, &rows),
        [AERZTE, CLEO, rows[1], rows[0]],
        "fewest first, 0s by name"
    );
    assert!(has_text(&harness, "Buchungen, aufsteigend sortiert"));

    harness
        .get_by_role_and_label(Role::Button, "Buchungen, aufsteigend sortiert")
        .click();
    harness.run();
    assert_eq!(
        shown(&harness, &rows),
        [rows[0], rows[1], AERZTE, CLEO],
        "most first, 0s by name"
    );
}

#[test]
fn the_bookings_title_is_in_english_too() {
    let (harness, _worker) = page_at("en", WIDE, people());

    assert_eq!(shown(&harness, &["Bookings"]), ["Bookings"]);
}

#[test]
fn in_a_narrow_window_the_bookings_column_goes_before_the_phone() {
    let (harness, _worker) = page_at("de", vec2(1000.0, 800.0), people());

    let titles = ["Name, aufsteigend sortiert", "E-Mail", "Telefon", "Buchungen"];
    assert_eq!(shown(&harness, &titles), titles[..3]);
}
