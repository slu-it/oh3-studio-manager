//! View tests of the customer picker on its own, above a text field.

use super::*;
use crate::test_support::{customer, customer_id, focused_name};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::Customer;
use rstest::rstest;

/// What the picker was given and returned.
pub(super) struct Fixture {
    picker: CustomerPicker,
    selected: Option<CustomerId>,
    required: bool,
    directory: Directory,
    pub(super) choices: Vec<Choice>,
    /// The text field "Titel", below the picker or `title_on_top` of it.
    title: String,
    title_on_top: bool,
    /// Whether an error line shows above the picker.
    pub(super) error_above: bool,
}

impl Fixture {
    /// Nobody selected, no customer needed.
    pub(super) fn of(customers: Vec<Customer>) -> Self {
        Self {
            picker: CustomerPicker::default(),
            selected: None,
            required: false,
            directory: Directory::of_customers(customers),
            choices: Vec::new(),
            title: String::new(),
            title_on_top: false,
            error_above: false,
        }
    }

    /// With the text field above the picker.
    pub(super) fn below_the_title(self) -> Self {
        Self {
            title_on_top: true,
            ..self
        }
    }

    fn required(self) -> Self {
        Self { required: true, ..self }
    }

    pub(super) fn selected(self, n: u128) -> Self {
        Self {
            selected: Some(customer_id(n)),
            ..self
        }
    }

    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    pub(super) fn harness(self, locale: &str) -> Harness<'static, Self> {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::builder()
            .with_size(vec2(440.0, 700.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, fixture: &mut Self| {
                    let title = |ui: &mut Ui, text: &mut String| {
                        let label = ui.label("Titel");
                        ui.text_edit_singleline(text).labelled_by(label.id);
                    };
                    if fixture.title_on_top {
                        title(ui, &mut fixture.title);
                    }
                    if fixture.error_above {
                        ui.label("Fehler");
                    }
                    let id = Id::unique("picker");
                    let choice = fixture
                        .picker
                        .show(ui, id, fixture.selected, fixture.required, &fixture.directory);
                    fixture.choices.extend(choice);
                    if !fixture.title_on_top {
                        title(ui, &mut fixture.title);
                    }
                },
                self,
            );
        harness.run();
        harness
    }
}

fn anna() -> Customer {
    customer(1, "Anna Weber", "anna@example.com", "0170 111")
}

fn archived(customer: Customer) -> Customer {
    Customer {
        archived: true,
        ..customer
    }
}

#[rstest]
#[case::nobody("de", Fixture::of(vec![anna()]), "Kunde, Kein Kunde")]
#[case::nobody_in_english("en", Fixture::of(vec![anna()]), "Customer, No customer")]
#[case::nobody_where_one_is_needed("de", Fixture::of(vec![anna()]).required(), "Kunde, Kunde wählen")]
#[case::nobody_needed_in_english("en", Fixture::of(vec![anna()]).required(), "Customer, Choose customer")]
#[case::somebody("de", Fixture::of(vec![anna()]).selected(1), "Kunde, Anna Weber")]
#[case::somebody_where_one_is_needed("en", Fixture::of(vec![anna()]).selected(1).required(), "Customer, Anna Weber")]
#[case::a_deleted_one("de", Fixture::of(vec![archived(anna())]).selected(1), "Kunde, Anna Weber (gelöscht)")]
#[case::a_deleted_one_in_english("en", Fixture::of(vec![archived(anna())]).selected(1), "Customer, Anna Weber (deleted)")]
#[case::one_the_app_does_not_know("de", Fixture::of(vec![anna()]).selected(9), "Kunde, –")]
fn the_button_names_the_customer_or_says_that_there_is_none(
    #[case] locale: &str,
    #[case] fixture: Fixture,
    #[case] expected: &str,
) {
    let harness = fixture.harness(locale);

    let names: Vec<_> = buttons(&harness).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, [expected]);
}

/// The buttons from top to bottom: their names and rects.
pub(super) fn buttons(harness: &Harness<'static, Fixture>) -> Vec<(String, egui::Rect)> {
    use egui_kittest::kittest::NodeT as _;
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .map(|node| (node.accesskit_node().label().unwrap_or_default(), node.rect()))
        .collect();
    found.sort_by(|(_, a), (_, b)| a.top().total_cmp(&b.top()));
    found
}

/// Clicks the picker's button.
pub(super) fn open(harness: &mut Harness<'static, Fixture>) {
    let (name, _) = buttons(harness).remove(0);
    harness.get_by_role_and_label(Role::Button, &name).click();
    harness.run();
}

/// The picker of `fixture`, opened.
pub(super) fn opened(locale: &str, fixture: Fixture) -> Harness<'static, Fixture> {
    let mut harness = fixture.harness(locale);
    open(&mut harness);
    harness
}

/// The names of the rows in the popup from top to bottom, the one that adds a customer last.
pub(super) fn rows(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let clear = [t!("table.search_clear")];
    let mut names: Vec<String> = buttons(harness).into_iter().map(|(name, _)| name).collect();
    names.remove(0);
    names.retain(|name| !clear.contains(&name.as_str().into()));
    names
}

fn berta() -> Customer {
    customer(2, "Berta Klein", "berta@example.com", "")
}

/// Anna, who has an email and a phone, Berta, who has only an email, Carla, who has neither, and Doris, who was deleted.
pub(super) fn some() -> Vec<Customer> {
    vec![
        customer(3, "Carla", "", ""),
        berta(),
        archived(customer(4, "Doris", "", "")),
        anna(),
    ]
}

pub(super) fn search<'h>(harness: &'h Harness<'static, Fixture>) -> Option<egui_kittest::Node<'h>> {
    use egui_kittest::kittest::NodeT as _;
    harness
        .query_all_by_role(Role::TextInput)
        .find(|node| node.accesskit_node().label().as_deref() != Some("Titel"))
}

pub(super) fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    harness.query_by_role(Role::ListBox).is_some()
}

#[rstest]
#[case::german("de", false, &["Kein Kunde", "Anna Weber, E-Mail anna@example.com, Telefon 0170 111", "Berta Klein, E-Mail berta@example.com", "Carla", "Neuer Kunde …"])]
#[case::where_a_customer_is_needed("de", true, &["Anna Weber, E-Mail anna@example.com, Telefon 0170 111", "Berta Klein, E-Mail berta@example.com", "Carla", "Neuer Kunde …"])]
#[case::english("en", false, &["No customer", "Anna Weber, Email anna@example.com, Phone 0170 111", "Berta Klein, Email berta@example.com", "Carla", "New customer …"])]
fn a_click_on_the_button_opens_the_list_of_customers_with_the_row_that_adds_one_last(
    #[case] locale: &str,
    #[case] required: bool,
    #[case] expected: &[&str],
) {
    let fixture = Fixture {
        required,
        ..Fixture::of(some())
    };
    let harness = opened(locale, fixture);

    assert!(is_open(&harness), "closed");
    assert_eq!(rows(&harness), expected);
}

#[test]
fn the_search_field_has_the_focus_once_the_list_is_open() {
    let harness = opened("de", Fixture::of(some()));

    assert!(search(&harness).is_some_and(|field| field.is_focused()));
}

#[test]
fn the_list_is_as_wide_as_the_button_below_it_and_six_rows_high_at_most() {
    let harness = opened("de", Fixture::of(crowd(20)));

    let button = buttons(&harness)[0].1;
    let list = harness.get_by_role(Role::ListBox).rect();
    let add = harness.get_by_role_and_label(Role::Button, "Neuer Kunde …").rect();
    assert_eq!(list.height(), 6.0 * MIN_TOUCH);
    assert!(
        list.top() > button.bottom() && add.top() >= list.bottom(),
        "{button:?} {list:?} {add:?}"
    );
    assert_eq!(add.height(), MIN_TOUCH);
    let popup = popup(&harness);
    assert!(
        (popup.width() - button.width()).abs() < 1.0 && (popup.left() - button.left()).abs() < 1.0,
        "{popup:?} {button:?}"
    );
    assert!(popup.contains_rect(list) && popup.contains_rect(add), "{popup:?}");
}

/// `n` customers, "Kunde 00001" and so on.
pub(super) fn crowd(n: u128) -> Vec<Customer> {
    (1..=n).map(|n| customer(n, &format!("Kunde {n:05}"), "", "")).collect()
}

/// The popup's background: the last one painted in the colour of windows.
pub(super) fn popup(harness: &Harness<'static, Fixture>) -> egui::Rect {
    let fill = harness.ctx.global_style().visuals.window_fill;
    let last = crate::test_support::filled_rects(harness, fill).pop();
    last.expect("no popup")
}

/// Clicks the button `name` and runs the frames that follow.
fn click(harness: &mut Harness<'static, Fixture>, name: &str) {
    harness.get_by_role_and_label(Role::Button, name).click();
    harness.run();
}

/// Types `text` into the search field.
pub(super) fn type_text(harness: &mut Harness<'static, Fixture>, text: &str) {
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
}

#[rstest]
#[case::a_customer("Berta Klein, E-Mail berta@example.com", Some(2))]
#[case::nobody("Kein Kunde", None)]
fn a_click_on_a_row_picks_it_once_closes_the_list_and_puts_the_focus_on_the_button(
    #[case] row: &str,
    #[case] expected: Option<u128>,
) {
    let mut harness = opened("de", Fixture::of(some()).selected(1));

    click(&mut harness, row);

    let choices = &harness.state().choices;
    assert_eq!(choices, &[Choice::Picked(expected.map(customer_id))]);
    assert!(!is_open(&harness), "still open");
    assert_eq!(focused_name(&harness).as_deref(), Some("Kunde, Anna Weber"));
}

#[rstest]
#[case::german("de", "  Anna B ", "„Anna B“ als neuen Kunden anlegen …", "Anna B")]
#[case::english("en", "Anna B", "Add \"Anna B\" as a new customer …", "Anna B")]
#[case::without_a_text("de", "", "Neuer Kunde …", "")]
#[case::with_only_spaces("en", "  ", "New customer …", "")]
fn the_last_row_asks_for_a_new_customer_named_as_typed_and_closes_the_list(
    #[case] locale: &str,
    #[case] typed: &str,
    #[case] row: &str,
    #[case] name: &str,
) {
    let mut harness = opened(locale, Fixture::of(some()));
    type_text(&mut harness, typed);

    click(&mut harness, row);

    assert_eq!(harness.state().choices, [Choice::New(name.to_owned())]);
    assert!(!is_open(&harness), "still open");
}

/// The names of the rows that are highlighted.
pub(super) fn highlighted(harness: &Harness<'static, Fixture>) -> Vec<String> {
    use egui::accesskit::Toggled;
    use egui_kittest::kittest::NodeT as _;
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

pub(super) fn press(harness: &mut Harness<'static, Fixture>, keys: &[egui::Key]) {
    for key in keys {
        harness.key_press(*key);
        harness.run();
    }
}

pub(super) const ANNA: &str = "Anna Weber, E-Mail anna@example.com, Telefon 0170 111";
const BERTA: &str = "Berta Klein, E-Mail berta@example.com";

#[test]
fn typing_lists_only_the_customers_found() {
    let mut harness = opened("de", Fixture::of(some()));

    type_text(&mut harness, "be");

    assert_eq!(
        rows(&harness),
        ["Kein Kunde", ANNA, BERTA, "„be“ als neuen Kunden anlegen …"]
    );
    type_text(&mut harness, "rta");
    assert_eq!(
        rows(&harness),
        ["Kein Kunde", BERTA, "„berta“ als neuen Kunden anlegen …"]
    );
}

#[rstest]
#[case::searched("de", some(), "zzz", "Keine Treffer")]
#[case::searched_in_english("en", some(), "zzz", "No matches")]
#[case::no_customers("de", Vec::new(), "", "Noch keine Kunden")]
#[case::only_deleted_ones("en", vec![archived(anna())], " ", "No customers yet")]
fn without_a_customer_to_show_the_list_says_so_above_the_row_that_adds_one(
    #[case] locale: &str,
    #[case] customers: Vec<Customer>,
    #[case] typed: &str,
    #[case] message: &str,
) {
    let mut harness = opened(locale, Fixture::of(customers));

    type_text(&mut harness, typed);

    let message = harness.get_by_role_and_label(Role::Label, message).rect();
    let all = buttons(&harness);
    let (nobody, add) = (&all[1], all.last().unwrap());
    let list = harness.get_by_role(Role::ListBox).rect();
    assert!(
        message.top() >= nobody.1.bottom() && message.bottom() <= add.1.top() && list.contains_rect(message),
        "{message:?} {all:?} {list:?}"
    );
}

#[rstest]
#[case::nothing_typed("", None)]
#[case::only_spaces("  ", None)]
#[case::a_text("a", Some(ANNA))]
#[case::another_text("berta", Some(BERTA))]
#[case::no_match("zzz", Some("„zzz“ als neuen Kunden anlegen …"))]
fn the_first_customer_found_is_highlighted_once_something_is_typed(
    #[case] typed: &str,
    #[case] expected: Option<&str>,
) {
    let mut harness = opened("de", Fixture::of(some()));

    type_text(&mut harness, typed);

    assert_eq!(highlighted(&harness), Vec::from_iter(expected));
}

#[test]
fn another_search_text_highlights_its_first_customer_and_none_highlights_nobody() {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, "a");
    press(&mut harness, &[egui::Key::ArrowDown]);
    assert_eq!(highlighted(&harness), [BERTA], "setup");

    type_text(&mut harness, "r");
    assert_eq!(highlighted(&harness), ["Carla"], "ar");

    press(&mut harness, &[egui::Key::Backspace, egui::Key::Backspace]);
    assert_eq!(highlighted(&harness), Vec::<String>::new());
}

#[rstest]
#[case::the_first_found("a", &[], Some(1))]
#[case::down("a", &[egui::Key::ArrowDown], Some(2))]
#[case::up_to_nobody("a", &[egui::Key::ArrowUp], None)]
#[case::down_and_up("a", &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowUp], Some(2))]
#[case::untyped_the_second_row("", &[egui::Key::ArrowDown, egui::Key::ArrowDown], Some(1))]
#[case::the_last_customer("", &[egui::Key::ArrowDown; 4], Some(3))]
#[case::back_from_the_row_that_adds_one("", &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowUp], Some(3))]
fn enter_picks_the_highlighted_row_and_puts_the_focus_on_the_button(
    #[case] typed: &str,
    #[case] arrows: &[egui::Key],
    #[case] expected: Option<u128>,
) {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, typed);
    press(&mut harness, arrows);

    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, [Choice::Picked(expected.map(customer_id))]);
    assert!(!is_open(&harness), "still open");
    assert_eq!(focused_name(&harness).as_deref(), Some("Kunde, Kein Kunde"));
}

#[test]
fn enter_without_a_highlighted_row_picks_nothing_and_stays_in_the_search_field() {
    let mut harness = opened("de", Fixture::of(some()));

    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, []);
    assert!(is_open(&harness));
    assert!(search(&harness).is_some_and(|field| field.is_focused()));
}

#[rstest]
#[case::without_a_match(some(), " zzz ", &[], "zzz")]
#[case::below_the_customers_found(some(), "a", &[egui::Key::ArrowDown; 3], "a")]
#[case::and_no_further(some(), "", &[egui::Key::ArrowDown; 9], "")]
#[case::without_any_customer(Vec::new(), "", &[egui::Key::ArrowDown; 2], "")]
fn enter_takes_the_row_that_adds_a_customer_when_it_is_highlighted(
    #[case] customers: Vec<Customer>,
    #[case] typed: &str,
    #[case] arrows: &[egui::Key],
    #[case] name: &str,
) {
    let mut harness = opened("de", Fixture::of(customers));
    type_text(&mut harness, typed);
    press(&mut harness, arrows);
    let add = rows(&harness).pop();
    assert_eq!(highlighted(&harness), Vec::from_iter(add));

    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, [Choice::New(name.to_owned())]);
    assert!(!is_open(&harness), "still open");
}

/// Replaces the customers while the list is open.
fn customers_changed(harness: &mut Harness<'static, Fixture>, customers: Vec<Customer>) {
    let directory = &mut harness.state_mut().directory;
    directory.replace_customers(customers);
    harness.run();
}

#[test]
fn the_highlight_stays_with_its_customer_when_another_comes_before_them() {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, "a");
    assert_eq!(highlighted(&harness), [ANNA], "setup");

    let mut more = some();
    more.push(customer(9, "Aaron", "", ""));
    customers_changed(&mut harness, more);
    assert_eq!(rows(&harness)[..3], ["Kein Kunde", "Aaron", ANNA], "setup");
    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, [Choice::Picked(Some(customer_id(1)))]);
}

#[test]
fn enter_picks_nothing_when_the_highlighted_customer_was_deleted_meanwhile() {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, "a");
    assert_eq!(highlighted(&harness), [ANNA], "setup");

    customers_changed(&mut harness, vec![archived(anna()), berta()]);
    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, []);
    assert!(is_open(&harness), "closed");
}

#[test]
fn a_customer_who_comes_to_match_takes_the_highlight_from_the_row_that_adds_one() {
    let mut harness = opened("de", Fixture::of(Vec::new()));
    type_text(&mut harness, "anna");
    assert_eq!(highlighted(&harness), ["„anna“ als neuen Kunden anlegen …"], "setup");

    customers_changed(&mut harness, some());

    assert_eq!(highlighted(&harness), [ANNA]);
}

#[test]
fn enter_picks_by_the_text_typed_in_the_same_frame() {
    let mut harness = opened("de", Fixture::of(some()));

    // A slow frame holds both (`Harness::event` would give each a frame of its own).
    harness.input_mut().events.extend([
        egui::Event::Text("berta".to_owned()),
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    harness.run();

    assert_eq!(harness.state().choices, [Choice::Picked(Some(customer_id(2)))]);
}

#[test]
fn the_open_list_keeps_its_place_and_size_whatever_is_found() {
    let mut harness = opened("de", Fixture::of(some()));
    let before = popup(&harness);

    for typed in ["b", "erta", "zzz"] {
        type_text(&mut harness, typed);
        assert_eq!(popup(&harness), before, "{typed}");
    }
}

#[test]
fn a_customer_just_added_shows_by_the_name_given_until_the_list_has_them() {
    let mut fixture = Fixture::of(vec![anna()]).selected(7);
    fixture.picker.added(customer_id(7), "Clara Neu".to_owned());
    let mut harness = fixture.harness("de");
    assert_eq!(buttons(&harness)[0].0, "Kunde, Clara Neu");

    harness.state_mut().directory = Directory::of_customers(vec![anna(), customer(7, "Clara Neumann", "", "")]);
    harness.run();
    assert_eq!(buttons(&harness)[0].0, "Kunde, Clara Neumann");

    harness.state_mut().directory = Directory::of_customers(vec![anna()]);
    harness.state_mut().selected = Some(customer_id(8));
    harness.run();
    assert_eq!(buttons(&harness)[0].0, "Kunde, –", "another customer");
}

#[test]
fn where_a_customer_is_needed_and_none_is_found_the_message_is_the_first_line() {
    let mut harness = opened("de", Fixture::of(some()).required());

    type_text(&mut harness, "zzz");

    let message = harness.get_by_role_and_label(Role::Label, "Keine Treffer").rect();
    let list = harness.get_by_role(Role::ListBox).rect();
    assert!(
        message.top() >= list.top() && message.bottom() <= list.top() + MIN_TOUCH,
        "{message:?} {list:?}"
    );
}

#[rstest]
#[case::known(1, Some("Anna Weber"))]
#[case::deleted(2, Some("Dora Gone (gelöscht)"))]
#[case::just_added(3, Some("Neu Kunde"))]
#[case::unknown(9, None)]
fn the_known_name_is_the_shown_name_the_added_name_or_none(#[case] id: u128, #[case] expected: Option<&str>) {
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale("de");
    let directory = Directory::of_customers(vec![anna(), archived(customer(2, "Dora Gone", "", ""))]);
    let mut picker = CustomerPicker::default();
    picker.added(customer_id(3), "Neu Kunde".to_owned());

    assert_eq!(picker.known_name(customer_id(id), &directory).as_deref(), expected);
}
