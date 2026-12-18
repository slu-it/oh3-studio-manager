//! The title at the top of the booking sheet: its placeholder, the info icon by its label and what Escape, Enter and Tab
//! do with them.

use super::*;
use crate::dialogs::layer_tests::hold_frame;

const ICON: &str = "Hinweis zum Titel";
const INFO: &str = "Optional. Ohne Titel zeigt die Buchung den Namen des Kunden.";
const ANNA: &str = "Anna Weber";

fn icon<'h>(harness: &'h Harness<'static, Fixture>) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::Button, ICON)
}

fn title_rect(harness: &Harness<'static, Fixture>) -> egui::Rect {
    text_input(harness, "Titel").rect()
}

/// The placeholder the title field names for a screen reader.
fn placeholder(harness: &Harness<'static, Fixture>) -> Option<String> {
    text_input(harness, "Titel")
        .accesskit_node()
        .placeholder()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The texts painted inside the title field in the last frame.
fn painted_in_title(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let field = title_rect(harness);
    crate::test_support::shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if field.contains(text.pos) => {
                Some(text.galley.text().to_owned()).filter(|text| !text.is_empty())
            }
            _ => None,
        })
        .collect()
}

fn sheet_with_anna() -> Harness<'static, Fixture> {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);
    harness
}

#[test]
fn the_title_is_above_the_customer_and_has_the_focus_on_open() {
    let harness = new_sheet("de");

    let customer = harness
        .get_by_role_and_label(Role::Button, "Kunde, Kunde wählen")
        .rect();
    assert!(
        title_rect(&harness).bottom() < customer.top(),
        "title above the customer"
    );
    assert_eq!(focused_name(&harness).as_deref(), Some("Titel"));
}

#[test]
fn the_placeholder_is_the_name_of_the_customer_picked_in_that_frame() {
    let mut harness = new_sheet("de");
    assert_eq!(placeholder(&harness), None, "no customer");
    assert_eq!(
        painted_in_title(&harness),
        Vec::<String>::new(),
        "no customer, nothing painted"
    );

    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);
    assert_eq!(placeholder(&harness).as_deref(), Some(ANNA));
    assert_eq!(painted_in_title(&harness), [ANNA]);

    pick(&mut harness, "Kunde, Anna Weber", "Bert Braun");
    assert_eq!(placeholder(&harness).as_deref(), Some("Bert Braun"));
    assert_eq!(painted_in_title(&harness), ["Bert Braun"]);
}

#[test]
fn the_edit_sheet_of_a_deleted_customers_booking_shows_the_marked_name() {
    let mut summary = booked(7, 2, date(2026, 12, 10), Confirmed, "", "");
    summary.booking.details = BookingInfo::parse(&RawBooking::default()).unwrap();
    let harness = edit_sheet(&summary);

    assert_eq!(placeholder(&harness).as_deref(), Some("Dora Gone (gelöscht)"));
}

#[test]
fn the_info_text_shows_on_hover_and_the_icon_is_a_button_with_a_name_and_a_description() {
    let mut harness = new_sheet("de");
    assert!(!has(&harness, INFO), "setup: not shown before");

    icon(&harness).hover();
    harness.run_steps(40);

    assert!(has(&harness, INFO), "tooltip");
    assert_eq!(icon(&harness).accesskit_node().description().as_deref(), Some(INFO));
}

#[test]
fn a_click_opens_the_popup_with_the_info_text_and_a_second_click_closes_it() {
    let mut harness = new_sheet("de");

    icon(&harness).click();
    harness.run_steps(10);
    assert!(has(&harness, INFO), "open");

    icon(&harness).click();
    harness.run_steps(10);
    assert!(!has(&harness, INFO), "closed");
}

#[test]
fn a_click_inside_the_popup_keeps_it_open_and_one_outside_closes_it() {
    let mut harness = new_sheet("de");
    icon(&harness).click();
    harness.run_steps(10);

    harness.get_by_label(INFO).click();
    harness.run_steps(10);
    assert!(has(&harness, INFO), "inside");

    harness.get_by_label("Neue Buchung").click();
    harness.run_steps(10);
    assert!(!has(&harness, INFO), "outside");
}

#[rstest::rstest]
#[case::space(egui::Key::Space)]
#[case::enter(egui::Key::Enter)]
fn space_and_enter_on_the_focused_icon_open_the_popup_and_save_nothing(#[case] key: egui::Key) {
    // With a customer, so that Enter would save if the icon let it.
    let mut harness = sheet_with_anna();
    icon(&harness).focus();
    harness.run();

    press(&mut harness, key);

    assert!(has(&harness, INFO), "{key:?}");
    assert_eq!(sent(&harness), [], "{key:?} saved");
}

#[test]
fn escape_with_the_popup_open_closes_the_popup_and_not_the_sheet() {
    let mut harness = sheet_with_anna();
    icon(&harness).click();
    harness.run_steps(10);
    assert!(has(&harness, INFO), "setup");

    hold_frame(&mut harness, egui::Key::Escape);
    assert!(
        !egui::Popup::is_any_open(&harness.ctx),
        "popup closed in the frame Escape went down"
    );
    assert!(is_open(&harness), "sheet open in that frame");
    harness.run_steps(5);

    assert!(!has(&harness, INFO), "popup closed");
    assert!(is_open(&harness), "sheet closed too");
    assert_eq!(sent(&harness), []);
}

#[test]
fn tab_goes_from_the_icon_to_the_title_and_shift_tab_back() {
    let mut harness = new_sheet("de");
    icon(&harness).focus();
    harness.run();

    press(&mut harness, egui::Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Titel"));

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness).as_deref(), Some(ICON));
}

#[test]
fn the_label_row_is_as_tall_as_the_label_and_the_hit_area_is_44_wide_and_clear_of_the_field() {
    let harness = new_sheet("de");

    let label = harness.get_by_role_and_label(Role::Label, "Titel");
    let icon = icon(&harness).rect();
    let label = label.rect();
    assert_eq!(icon.height(), label.height(), "as tall as the label row");
    assert!(icon.width() >= crate::style::MIN_TOUCH, "{icon:?} wide enough");
    assert!(
        icon.bottom() <= title_rect(&harness).top(),
        "{icon:?} overlaps the field"
    );
    assert!(
        icon.left() < label.right() + 12.0 && icon.right() > label.right(),
        "next to the label"
    );
}

#[test]
fn the_field_starts_where_it_did_with_the_label_alone() {
    // The label row of the other text fields has the label's height only: the field starts a label and a gap below it.
    let harness = new_sheet("de");

    let label = harness.get_by_role_and_label(Role::Label, "Titel").rect();
    let gap = title_rect(&harness).top() - label.bottom();
    let people = harness.get_by_role_and_label(Role::Label, "Personen").rect();
    let people_gap = text_input(&harness, "Personen").rect().top() - people.bottom();
    assert_eq!(gap, people_gap);
}

/// The title is drawn above the picker: the frame of the click that picks must still show the new name, not the next one.
#[test]
fn the_frame_of_the_click_that_picks_a_customer_already_shows_the_name_as_placeholder() {
    let mut harness = new_sheet("de");
    click_button(&mut harness, "Kunde, Kunde wählen");
    harness.get_by_role_and_label(Role::Button, ANNA_ROW).click();

    harness.step();

    assert_eq!(placeholder(&harness).as_deref(), Some(ANNA));
    assert_eq!(painted_in_title(&harness), [ANNA]);
}

#[test]
fn the_hit_area_is_centred_on_the_glyph_right_of_the_label() {
    let harness = new_sheet("de");

    let label = harness.get_by_role_and_label(Role::Label, "Titel").rect();
    let area = icon(&harness).rect();
    let glyphs: Vec<egui::Rect> = crate::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == egui_phosphor::regular::INFO => {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(glyphs.len(), 1, "{glyphs:?}");
    let glyph = glyphs[0];
    assert!(
        (glyph.center().x - area.center().x).abs() <= 0.5,
        "{glyph:?} in {area:?} across"
    );
    assert!(
        (glyph.center().y - area.center().y).abs() <= 0.5,
        "{glyph:?} in {area:?} down"
    );
    assert!(
        (glyph.center().y - label.center().y).abs() <= 1.0,
        "{glyph:?} level with {label:?}"
    );
    assert!(glyph.left() > label.right(), "{glyph:?} right of {label:?}");
    assert!(glyph.left() - label.right() <= 12.0, "{glyph:?} next to {label:?}");
}

#[test]
fn enter_in_the_title_saves_after_the_popup_was_opened_from_the_keyboard_and_tab_moved_on() {
    let mut harness = sheet_with_anna();
    icon(&harness).focus();
    harness.run();
    press(&mut harness, egui::Key::Space);
    assert!(has(&harness, INFO), "setup: popup open");
    press(&mut harness, egui::Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Titel"), "setup");
    harness.event(egui::Event::Text("Shooting".to_owned()));
    harness.run();

    hold_frame(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness).len(), 1, "saved in the frame Enter went down");
    assert!(!has(&harness, INFO), "popup closed");
}

#[test]
fn a_popup_opened_by_a_click_stays_open_while_the_focus_stays_where_it_was() {
    let mut harness = new_sheet("de");
    assert_eq!(focused_name(&harness).as_deref(), Some("Titel"), "setup");

    icon(&harness).click();
    harness.run_steps(20);

    assert!(has(&harness, INFO));
}

#[test]
fn the_popup_text_wraps_at_280_points() {
    let mut harness = new_sheet("de");
    icon(&harness).click();
    harness.run_steps(10);

    let text = harness.get_by_label(INFO).rect();

    assert!(text.width() <= 280.0, "{text:?}");
    assert!(text.height() > 24.0, "{text:?} is one line");
}

/// In a window so low that the fields scroll, the icon that Shift+Tab reaches from the title is scrolled into view.
#[test]
fn shift_tab_to_the_icon_scrolls_it_into_view_in_a_low_window() {
    let mut harness = harness_with(
        "de",
        egui::vec2(800.0, 300.0),
        |dialogs| dialogs.open_new_booking(TODAY),
        |fixture| fixture.directory = Directory::of(people(), Vec::new()),
    );
    text_input(&harness, "Notiz").focus();
    harness.run_steps(20);
    text_input(&harness, "Titel").focus();
    harness.run_steps(20);
    // Scrolled down by the note, the title and the icon above it are partly out of view.
    harness.get_by_label("Notiz").scroll_to_me();
    harness.run_steps(20);
    assert!(
        icon(&harness).rect().top() < harness.get_by_label("Neue Buchung").rect().bottom(),
        "setup: icon is above the view"
    );

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run_steps(20);

    assert_eq!(focused_name(&harness).as_deref(), Some(ICON));
    let heading = harness.get_by_label("Neue Buchung").rect();
    assert!(
        icon(&harness).rect().top() >= heading.bottom(),
        "{:?} below {heading:?}",
        icon(&harness).rect()
    );
}
