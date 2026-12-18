//! View tests of the entry sheet's booking: the list of the day's bookings, what picking one or none does to the date and
//! the customer. The button that opens the booking is in `open_booking_tests.rs`. The booking sheet above this one is in `dialogs/stacked_booking_tests.rs`.

use rstest::rstest;

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::flow_tests::{checked, is_open, save_of, sent, titled};
use super::tests::*;
use super::*;
use crate::app::directory::Directory;
use crate::booking_status;
use crate::style::MIN_TOUCH;
use crate::test_support::{booked, click_button, customer, customer_id, press, shapes};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingId, BookingStatus, BookingSummary, CalendarEntry, Customer};

const TUESDAY: jiff::civil::Date = jiff::civil::date(2026, 12, 15);
const MONDAY_BUTTON: &str = "Datum, Montag, 14. Dezember 2026";
const FIXED: &str = "Der Tag gehört zur Buchung. Er lässt sich dort ändern.";

pub(super) const ANNAS: &str = "Bestätigt, Anna Weber, 4 Personen";
pub(super) const WEDDING: &str = "Angefragt, Hochzeit, Berta Klein";
const CANCELLED: &str = "Storniert, Anna Weber";
const NEW: &str = "Neue Buchung …";

pub(super) const fn in_booking(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

pub(super) const fn own(n: u128) -> EntryLink {
    EntryLink::Standalone(Some(customer_id(n)))
}

/// Anna (1), Berta (2) and Carla (3), who was deleted.
pub(super) fn customers() -> Vec<Customer> {
    vec![
        customer(1, "Anna Weber", "", "0170 111"),
        customer(2, "Berta Klein", "berta@example.com", ""),
        Customer {
            archived: true,
            ..customer(3, "Carla Alt", "", "")
        },
    ]
}

/// On the 14th Anna's for 4 people (5), Berta's "Hochzeit" (6), a cancelled one of Anna's (7) and Carla's (8); on the 15th
/// Berta's (9).
pub(super) fn bookings() -> Vec<BookingSummary> {
    vec![
        booked(5, 1, DAY, BookingStatus::Confirmed, "", "4"),
        booked(6, 2, DAY, BookingStatus::Requested, "Hochzeit", ""),
        booked(7, 1, DAY, BookingStatus::Cancelled, "", ""),
        booked(8, 3, DAY, BookingStatus::Done, "", "1"),
        booked(9, 2, TUESDAY, BookingStatus::Editing, "", ""),
    ]
}

/// The sheet opened by `open` among [`customers`] and [`bookings`].
pub(super) fn sheet(locale: &str, open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    harness_with(locale, egui::vec2(800.0, 1400.0), open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of(customers(), bookings());
    })
}

/// The sheet of a new entry with `link`.
pub(super) fn new(link: EntryLink) -> Harness<'static, Fixture> {
    let draft = EntryDraft { link, ..new_draft() };
    sheet("de", |dialogs| dialogs.open_new_entry(draft))
}

/// The entry 7, "Shooting" on the 14th, with `link`.
pub(super) fn stored(link: EntryLink) -> CalendarEntry {
    CalendarEntry {
        link,
        ..titled(7, 1, "Shooting")
    }
}

/// The sheet editing [`stored`].
pub(super) fn edit(link: EntryLink) -> Harness<'static, Fixture> {
    sheet("de", |dialogs| dialogs.open_edit_entry(&stored(link)))
}

/// The names of the open list's items, top to bottom, with whether each is marked as the current one.
fn items(harness: &Harness<'static, Fixture>) -> Vec<(String, bool)> {
    let below = harness.get_by_role_and_label(Role::ComboBox, "Buchung").rect();
    let mut found: Vec<(f32, String, bool)> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| {
            node.accesskit_node().toggled().is_some() || node.accesskit_node().label().as_deref() == Some(NEW)
        })
        .map(|node| {
            let marked = node.accesskit_node().toggled() == Some(Toggled::True);
            (
                node.rect().top(),
                node.accesskit_node().label().unwrap_or_default(),
                marked,
            )
        })
        .collect();
    assert!(found.iter().all(|(top, ..)| *top >= below.bottom()), "{found:?}");
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name, marked)| (name, marked)).collect()
}

/// [`items`] as expected: each name, the one marked being `current`.
fn expected(names: &[&str], current: &str) -> Vec<(String, bool)> {
    names
        .iter()
        .map(|name| ((*name).to_owned(), *name == current))
        .collect()
}

/// The link of the entry the last save carries.
fn saved_link(harness: &Harness<'static, Fixture>) -> Option<EntryLink> {
    match sent(harness).pop() {
        Some(crate::store::StoreCommand::SaveEntry { entry, .. }) => Some(entry.link),
        _ => None,
    }
}

fn date_is_locked(harness: &Harness<'static, Fixture>) -> bool {
    let button = harness.get_by_role_and_label(Role::Button, MONDAY_BUTTON);
    let locked = button.accesskit_node().is_disabled();
    assert_eq!(has_text(harness, FIXED), locked, "the hint");
    locked
}

#[test]
fn the_list_has_no_booking_then_a_new_one_in_the_accent_colour_and_the_days_bookings() {
    let mut harness = new(EntryLink::Standalone(None));
    assert_eq!(combo_value(&harness, "Buchung"), "Ohne Buchung");
    let (field, below) = (
        harness.get_by_role_and_label(Role::ComboBox, "Buchung").rect(),
        harness.get_by_role_and_label(Role::Label, "Kunde").rect(),
    );
    assert!(field.bottom() <= below.top(), "not above the customer");

    point_at(&mut harness, Role::ComboBox, "Buchung");

    let carlas = "Abgeschlossen, Carla Alt (gelöscht), 1 Person";
    assert_eq!(
        items(&harness),
        expected(&["Ohne Buchung", NEW, ANNAS, WEDDING, carlas], "Ohne Buchung")
    );
    let accent = harness.ctx.global_style().visuals.hyperlink_color;
    let drawn: Vec<(String, egui::Color32)> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => {
                let color = text.galley.job.sections.first()?.format.color;
                Some((text.galley.text().to_owned(), color))
            }
            _ => None,
        })
        .collect();
    assert!(drawn.contains(&(NEW.to_owned(), accent)), "{drawn:?}");
    for status in [BookingStatus::Confirmed, BookingStatus::Requested, BookingStatus::Done] {
        let icon = booking_status::glyph(status);
        assert_eq!(drawn.iter().filter(|(text, _)| text == icon).count(), 1, "{status:?}");
    }
}

// The booking's item names its customer and people already: the customer field is not there at all.
#[rstest]
#[case::with_people("de", ANNAS, 5, "Anna Weber", FIXED)]
#[case::without("de", WEDDING, 6, "Berta Klein", FIXED)]
#[case::in_english(
    "en",
    "Confirmed, Anna Weber, 4 people",
    5,
    "Anna Weber",
    "The day belongs to the booking. Change it there."
)]
fn a_picked_booking_locks_the_date_and_leaves_out_the_customer_field(
    #[case] locale: &str,
    #[case] item: &str,
    #[case] n: u128,
    #[case] customer: &str,
    #[case] hint: &str,
) {
    let draft = EntryDraft {
        link: own(1),
        ..new_draft()
    };
    let mut harness = sheet(locale, |dialogs| dialogs.open_new_entry(draft));
    let (booking, date, field, save) = if locale == "de" {
        ("Buchung", MONDAY_BUTTON, "Kunde", "Speichern")
    } else {
        ("Booking", "Date, Monday 14 December 2026", "Customer", "Save")
    };

    pick(&mut harness, booking, item);

    assert_eq!(combo_value(&harness, booking), item);
    let button = harness.get_by_role_and_label(Role::Button, date);
    assert!(button.accesskit_node().is_disabled());
    let hint = harness.get_by_role_and_label(Role::Label, hint).rect();
    assert!(
        hint.top() >= button.rect().bottom() && hint.top() < button.rect().bottom() + MIN_TOUCH,
        "{hint:?} not under the date"
    );
    assert!(
        harness.query_by_role_and_label(Role::Label, field).is_none(),
        "the customer field's label is still there"
    );
    assert!(
        harness.query_by_label_contains(&format!("{customer} · ")).is_none()
            && harness.query_by_role_and_label(Role::Label, customer).is_none(),
        "the customer is still shown on their own"
    );
    assert!(
        harness.query_by_label_contains(&format!("{field}, ")).is_none(),
        "the picker is still there"
    );
    click_button(&mut harness, save);
    assert_eq!(saved_link(&harness), Some(in_booking(n)));
}

#[rstest]
#[case::of_the_stored_booking(edit(in_booking(5)), "Anna Weber", own(1))]
#[case::of_a_stored_booking_of_a_deleted_customer(edit(in_booking(8)), "Carla Alt (gelöscht)", own(3))]
#[case::of_a_new_entrys_booking(new(in_booking(6)), "Berta Klein", own(2))]
#[case::of_a_new_entrys_booking_of_a_deleted_customer(new(in_booking(8)), "Kein Kunde", EntryLink::Standalone(None))]
fn without_its_booking_the_entry_is_for_the_bookings_customer_and_may_have_another_date(
    #[case] mut harness: Harness<'static, Fixture>,
    #[case] customer: &str,
    #[case] link: EntryLink,
) {
    assert!(date_is_locked(&harness), "setup");

    pick(&mut harness, "Buchung", "Ohne Buchung");

    assert!(!date_is_locked(&harness));
    harness.get_by_role_and_label(Role::Button, &format!("Kunde, {customer}"));
    click_button(&mut harness, "Speichern");
    assert_eq!(saved_link(&harness), Some(link));
}

#[test]
fn no_booking_picked_for_an_entry_without_one_changes_nothing() {
    let mut harness = edit(own(2));

    pick(&mut harness, "Buchung", "Ohne Buchung");
    harness.get_by_role_and_label(Role::Button, "Kunde, Berta Klein");
    click_button(&mut harness, "Speichern");

    assert_eq!((sent(&harness), is_open(&harness)), (Vec::new(), false));
}

#[test]
fn the_stored_booking_picked_again_is_no_change() {
    let mut harness = edit(in_booking(5));

    pick(&mut harness, "Buchung", "Ohne Buchung");
    pick(&mut harness, "Buchung", ANNAS);
    click_button(&mut harness, "Speichern");

    assert_eq!((sent(&harness), is_open(&harness)), (Vec::new(), false));
}

#[test]
fn another_date_lists_the_bookings_of_that_day() {
    let mut harness = new(EntryLink::Standalone(None));
    click_button(&mut harness, MONDAY_BUTTON);
    click_button(&mut harness, "Dienstag, 15. Dezember 2026");

    pick(&mut harness, "Buchung", "Nachbearbeitung, Berta Klein");
    click_button(&mut harness, "Speichern");

    let expected = EntryDraft {
        date: TUESDAY,
        link: in_booking(9),
        ..new_draft()
    };
    assert_eq!(sent(&harness), [save_of(1, None, checked(&expected))]);
}

#[test]
fn an_entry_of_a_cancelled_booking_lists_that_one_too_also_after_another_was_picked() {
    let mut harness = edit(in_booking(7));
    assert_eq!(combo_value(&harness, "Buchung"), CANCELLED);

    for current in [CANCELLED, ANNAS] {
        point_at(&mut harness, Role::ComboBox, "Buchung");
        let carlas = "Abgeschlossen, Carla Alt (gelöscht), 1 Person";
        assert_eq!(
            items(&harness),
            expected(&["Ohne Buchung", NEW, ANNAS, WEDDING, CANCELLED, carlas], current)
        );
        point_at(&mut harness, Role::Button, ANNAS);
    }
}

#[test]
fn a_booking_the_app_does_not_know_shows_as_unknown_and_stays_with_the_entry() {
    let mut harness = edit(in_booking(99));

    assert_eq!(combo_value(&harness, "Buchung"), "–");
    assert!(harness.query_by_role_and_label(Role::Label, "Kunde").is_none());
    assert!(date_is_locked(&harness));
    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Speichern");
    assert_eq!(saved_link(&harness), Some(in_booking(99)));
}

/// A title longer than the dropdown is wide.
const LONG: &str = "Hochzeit mit hundert Gästen aus aller Welt und einer Band im Garten hinter dem Haus";

/// The sheet of an entry in booking 5, which has the title [`LONG`], 4 people and the status editing.
fn with_a_long_title(harness: &mut Harness<'static, Fixture>) {
    let long = booked(5, 1, DAY, BookingStatus::Editing, LONG, "4");
    harness.state_mut().directory.replace_bookings(vec![long]);
    harness.run_steps(4);
}

/// The texts painted as exactly `text`: where, whether cut, and what is left of them.
fn drawn(harness: &Harness<'static, Fixture>, text: &str) -> Vec<(egui::Rect, bool, String)> {
    let found = |shape| match shape {
        egui::Shape::Text(shape) if shape.galley.text() == text => Some((
            shape.galley.rect.translate(shape.pos.to_vec2()),
            shape.galley.elided,
            shape.galley.rows[0].text(),
        )),
        _ => None,
    };
    shapes(harness).into_iter().filter_map(found).collect()
}

#[test]
fn a_long_title_is_cut_at_its_end_in_the_field_and_in_the_list_and_keeps_its_icon() {
    let mut harness = new(in_booking(5));
    with_a_long_title(&mut harness);
    let field = harness.get_by_role_and_label(Role::ComboBox, "Buchung").rect();
    let row = harness.get_by_role_and_label(Role::TextInput, "Titel").rect();
    assert_eq!((field.x_range(), field.height()), (row.x_range(), MIN_TOUCH));
    let whole = format!("{LONG}, Anna Weber, 4 Personen");
    assert_eq!(combo_value(&harness, "Buchung"), format!("Nachbearbeitung, {whole}"));

    point_at(&mut harness, Role::ComboBox, "Buchung");

    let icons = drawn(&harness, booking_status::glyph(BookingStatus::Editing));
    let texts = drawn(&harness, &whole);
    assert_eq!((icons.len(), texts.len()), (2, 2), "the field's and the list's");
    for ((icon, icon_cut, _), (text, cut, left)) in icons.iter().zip(&texts) {
        assert!(!icon_cut && *cut && left.ends_with('…'), "{left}");
        assert!(icon.right() <= text.left(), "{icon:?} {text:?}");
        assert!(field.x_range().contains(text.right()), "{text:?} out of {field:?}");
    }
}

/// How many of the texts that start with `start` are whole in the part of the list that shows.
fn whole_items(harness: &Harness<'static, Fixture>, start: &str) -> usize {
    let whole = |clipped: &&egui::epaint::ClippedShape| match &clipped.shape {
        egui::Shape::Text(text) if text.galley.text().starts_with(start) => {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            clipped.clip_rect.contains_rect(rect)
        }
        _ => false,
    };
    harness.output().shapes.iter().filter(whole).count()
}

#[test]
fn a_long_list_shows_six_items_and_opens_with_the_new_booking_in_view_however_it_was_left() {
    let mut harness = new(EntryLink::Standalone(None));
    let many = (10..22).map(|n| booked(n, 1, DAY, BookingStatus::Editing, &format!("Nr. {n}"), ""));
    harness.state_mut().directory.replace_bookings(many.collect());
    harness.run();

    point_at(&mut harness, Role::ComboBox, "Buchung");
    // Below "no booking" and the new one.
    assert_eq!((whole_items(&harness, NEW), whole_items(&harness, "Nr. ")), (1, 4));

    harness.hover_at(harness.get_by_role_and_label(Role::Button, NEW).rect().center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: egui::vec2(0.0, -300.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(10);
    assert_eq!(
        whole_items(&harness, NEW),
        0,
        "the list does not stay where it is scrolled to"
    );
    press(&mut harness, egui::Key::Escape);
    point_at(&mut harness, Role::ComboBox, "Buchung");

    assert_eq!(whole_items(&harness, NEW), 1, "out of view when the list opens again");
}

#[test]
fn picking_a_booking_shows_no_other_fields_error() {
    let draft = EntryDraft {
        studio: None,
        ..new_draft()
    };
    let mut harness = sheet("de", |dialogs| dialogs.open_new_entry(draft));

    pick(&mut harness, "Buchung", ANNAS);

    assert!(!has_text(&harness, "Bitte ein Studio wählen"));
}

#[test]
fn enter_on_the_booking_opens_its_list_and_saves_nothing_and_escape_closes_only_the_list() {
    let mut harness = edit(own(1));
    type_into(&mut harness, "Titel", " neu");
    harness.get_by_role_and_label(Role::ComboBox, "Buchung").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);
    assert!(has_text(&harness, NEW), "the list did not open");
    press(&mut harness, egui::Key::Escape);

    assert!(!has_text(&harness, NEW), "the list is still open");
    assert_eq!((sent(&harness), is_open(&harness)), (Vec::new(), true));
}

#[test]
fn picking_a_booking_changes_the_placeholder_to_its_title_or_its_customer() {
    let mut harness = new(own(1));
    assert_eq!(title_placeholder(&harness).as_deref(), Some("Anna Weber"), "setup");

    pick(&mut harness, "Buchung", WEDDING);
    assert_eq!(
        title_placeholder(&harness).as_deref(),
        Some("Hochzeit"),
        "a booking with a title"
    );
    assert_eq!(painted_in_title(&harness), ["Hochzeit"]);

    pick(&mut harness, "Buchung", ANNAS);
    assert_eq!(
        title_placeholder(&harness).as_deref(),
        Some("Anna Weber"),
        "a booking without"
    );
}

#[test]
fn a_booking_of_a_deleted_customer_without_a_title_has_the_marked_name_and_taking_the_entry_out_of_it_has_none() {
    let mut harness = new(in_booking(8));
    assert_eq!(
        title_placeholder(&harness).as_deref(),
        Some("Carla Alt (gelöscht)"),
        "setup"
    );

    pick(&mut harness, "Buchung", "Ohne Buchung");

    assert_eq!(title_placeholder(&harness), None);
    assert_eq!(painted_in_title(&harness), Vec::<String>::new());
}

/// Clicks the dropdown `dropdown` open, then the item `item` with press and release in separate frames, and stops after
/// the frame of the release.
fn click_item_and_stop(harness: &mut Harness<'static, Fixture>, dropdown: &str, item: &str) {
    point_at(harness, Role::ComboBox, dropdown);
    let pos = harness.get_by_role_and_label(Role::Button, item).rect().center();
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
}

/// The title is drawn above the dropdown: the frame of the click that picks must still show the new placeholder.
#[test]
fn the_frame_of_the_click_that_picks_a_booking_already_shows_its_title_as_placeholder() {
    let mut harness = new(own(1));

    click_item_and_stop(&mut harness, "Buchung", WEDDING);

    assert_eq!(title_placeholder(&harness).as_deref(), Some("Hochzeit"));
    assert_eq!(painted_in_title(&harness), ["Hochzeit"]);
}

#[test]
fn the_frame_of_the_click_that_takes_the_entry_out_of_its_booking_already_shows_the_customer_as_placeholder() {
    let mut harness = new(in_booking(6));
    assert_eq!(title_placeholder(&harness).as_deref(), Some("Hochzeit"), "setup");

    click_item_and_stop(&mut harness, "Buchung", "Ohne Buchung");

    assert_eq!(title_placeholder(&harness).as_deref(), Some("Berta Klein"));
}
