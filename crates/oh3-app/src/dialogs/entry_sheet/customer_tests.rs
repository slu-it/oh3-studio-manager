//! View tests of the entry sheet's customer: picking one, keeping a deleted one, and the customer of a booking's entry.

use rstest::rstest;

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::flow_tests::{checked, is_open, save_of, sent, titled};
use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingId, CalendarEntry, Customer, EntryLink};
use oh3_ui::directory::Directory;
use oh3_ui::style::MIN_TOUCH;
use oh3_ui::test_support::{booking, click_button, customer, customer_id, painted_in_field, placeholder_of, press};

/// Anna (1), Berta (2) and Carla (3), who was deleted.
fn customers() -> Vec<Customer> {
    vec![
        customer(1, "Anna Weber", "", "0170 111"),
        customer(2, "Berta Klein", "berta@example.com", ""),
        Customer {
            archived: true,
            ..customer(3, "Carla Alt", "", "")
        },
    ]
}

fn booking_id(n: u128) -> BookingId {
    BookingId(uuid::Uuid::from_u128(n))
}

/// The sheet opened by `open` among [`customers`] and the bookings 5, Anna's, and 6, Carla's.
fn sheet(locale: &str, open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    harness_with(locale, egui::vec2(800.0, 1400.0), open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of(customers(), vec![booking(5, 1, DAY), booking(6, 3, DAY)]);
    })
}

/// The entry 7, "Shooting", with `link`.
fn linked(link: EntryLink) -> CalendarEntry {
    CalendarEntry {
        link,
        ..titled(7, 1, "Shooting")
    }
}

/// The sheet editing [`linked`].
fn edit(link: EntryLink) -> Harness<'static, Fixture> {
    sheet("de", |dialogs| dialogs.open_edit_entry(&linked(link)))
}

const ANNA: EntryLink = EntryLink::Standalone(Some(oh3_ui::test_support::customer_id(1)));

/// Opens the picker, whose button is `button`, and clicks the row `row`.
fn pick_customer(harness: &mut Harness<'static, Fixture>, button: &str, row: &str) {
    click_button(harness, button);
    click_button(harness, row);
}

/// What the sheet saved last was for.
fn saved_link(harness: &Harness<'static, Fixture>) -> Option<EntryLink> {
    match sent(harness).pop() {
        Some(oh3_ui::store::StoreCommand::SaveEntry { entry, .. }) => Some(entry.link),
        _ => None,
    }
}

#[test]
fn a_new_entry_is_for_nobody_until_a_customer_is_picked_and_is_saved_with_them() {
    let mut harness = sheet("de", |dialogs| dialogs.open_new_entry(new_draft()));

    pick_customer(
        &mut harness,
        "Kunde, Kein Kunde",
        "Berta Klein, E-Mail berta@example.com",
    );
    harness.get_by_role_and_label(Role::Button, "Kunde, Berta Klein");
    click_button(&mut harness, "Speichern");

    let expected = EntryDraft {
        link: EntryLink::Standalone(Some(customer_id(2))),
        ..new_draft()
    };
    assert_eq!(sent(&harness), [save_of(1, None, checked(&expected))]);
}

#[rstest]
#[case::another("Berta Klein, E-Mail berta@example.com", EntryLink::Standalone(Some(customer_id(2))))]
#[case::nobody("Kein Kunde", EntryLink::Standalone(None))]
fn another_customer_alone_is_a_change_that_save_sends(#[case] row: &str, #[case] expected: EntryLink) {
    let mut harness = edit(ANNA);

    pick_customer(&mut harness, "Kunde, Anna Weber", row);
    click_button(&mut harness, "Speichern");

    let changed = EntryDraft::from_entry(&linked(expected));
    assert_eq!(sent(&harness), [save_of(1, Some(linked(ANNA).id), checked(&changed))]);
}

#[rstest]
#[case::at_once(false)]
#[case::after_another_one(true)]
fn the_same_customer_picked_again_is_no_change(#[case] another: bool) {
    let mut harness = edit(ANNA);

    let mut shown = "Kunde, Anna Weber";
    if another {
        pick_customer(&mut harness, shown, "Berta Klein, E-Mail berta@example.com");
        shown = "Kunde, Berta Klein";
    }
    pick_customer(&mut harness, shown, "Anna Weber, Telefon 0170 111");
    click_button(&mut harness, "Speichern");

    assert_eq!((sent(&harness), is_open(&harness)), (Vec::new(), false));
}

#[test]
fn a_deleted_customer_stays_with_the_entry_but_cannot_be_picked_again() {
    let carla = EntryLink::Standalone(Some(customer_id(3)));
    let mut harness = edit(carla);
    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Speichern");
    assert_eq!(saved_link(&harness), Some(carla));

    let mut harness = edit(carla);
    pick_customer(
        &mut harness,
        "Kunde, Carla Alt (gelöscht)",
        "Anna Weber, Telefon 0170 111",
    );
    click_button(&mut harness, "Kunde, Anna Weber");
    assert!(
        has_text(&harness, "Berta Klein, E-Mail berta@example.com"),
        "setup: the list is open"
    );
    assert!(harness.query_by_label_contains("Carla").is_none());
}

// The booking's item names its customer: the sheet has no customer field, neither a picker nor the name to read.
#[rstest]
#[case::known("de", 5, "Kunde", "Anna Weber")]
#[case::of_a_deleted_customer("en", 6, "Customer", "Carla Alt (deleted)")]
#[case::not_known("de", 9, "Kunde", "–")]
fn an_entry_of_a_booking_has_no_customer_field_and_keeps_its_booking(
    #[case] locale: &str,
    #[case] n: u128,
    #[case] label: &str,
    #[case] name: &str,
) {
    let link = EntryLink::Booking(booking_id(n));
    let mut harness = sheet(locale, |dialogs| dialogs.open_edit_entry(&linked(link)));

    assert!(
        harness.query_by_role_and_label(Role::Label, label).is_none(),
        "the field's label"
    );
    assert!(
        harness.query_by_role_and_label(Role::Label, name).is_none(),
        "the name on its own"
    );
    let picker = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|name| name.starts_with(label));
    assert_eq!(picker, None);

    let (title, save) = if locale == "de" {
        ("Titel", "Speichern")
    } else {
        ("Title", "Save")
    };
    type_into(&mut harness, title, " neu");
    click_button(&mut harness, save);
    assert_eq!(saved_link(&harness), Some(link));
}

#[test]
fn escape_closes_the_open_customer_list_and_leaves_the_sheet() {
    let mut harness = edit(ANNA);
    click_button(&mut harness, "Kunde, Anna Weber");
    assert!(has_text(&harness, "Kein Kunde"), "setup: the list is open");

    press(&mut harness, egui::Key::Escape);

    assert!(!has_text(&harness, "Kein Kunde"), "list still open");
    assert!(is_open(&harness), "the sheet closed with the list");
}

#[test]
fn enter_picks_the_customer_and_saves_nothing() {
    let mut harness = edit(ANNA);
    click_button(&mut harness, "Kunde, Anna Weber");
    harness.event(egui::Event::Text("berta".to_owned()));
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    harness.get_by_role_and_label(Role::Button, "Kunde, Berta Klein");
    press(&mut harness, egui::Key::Enter);
    assert!(has_text(&harness, "Kein Kunde"), "Enter on the button opens the list");
    assert_eq!(sent(&harness), []);
}

#[test]
fn with_the_customer_button_scrolled_out_of_view_nothing_is_painted_at_a_place_that_is_none() {
    let mut harness = harness_with(
        "de",
        egui::vec2(800.0, 300.0),
        |dialogs| dialogs.open_new_entry(new_draft()),
        |fixture| confirm(fixture, Vec::new()),
    );
    harness.run_steps(8);
    // All the way down, then all the way up: the button is out of view at one end at least.
    for role in [Role::MultilineTextInput, Role::ComboBox] {
        let label = if role == Role::ComboBox { "Studio" } else { "Notiz" };
        harness.get_by_role_and_label(role, label).focus();
        harness.run_steps(8);

        let shapes = oh3_ui::test_support::shapes(&harness);
        let strays: Vec<_> = shapes
            .iter()
            .filter(|shape| match shape {
                egui::Shape::Path(path) => !path.points.iter().all(|point| point.is_finite()),
                egui::Shape::LineSegment { points, .. } => !points.iter().all(|point| point.is_finite()),
                egui::Shape::Rect(rect) => !rect.rect.is_finite(),
                egui::Shape::Circle(circle) => !circle.center.is_finite(),
                egui::Shape::Text(text) => !text.pos.is_finite(),
                _ => false,
            })
            .collect();
        assert!(strays.is_empty(), "{label}: {strays:?}");
    }
}

#[test]
fn in_a_short_window_the_open_customer_list_is_whole_and_moving_in_it_does_not_scroll_the_sheet() {
    let crowd: Vec<Customer> = (1..=20)
        .map(|n| customer(n, &format!("Kunde {n:02}"), "", ""))
        .collect();
    let mut harness = harness_with(
        "de",
        egui::vec2(800.0, 500.0),
        |dialogs| dialogs.open_new_entry(new_draft()),
        |fixture| {
            confirm(fixture, Vec::new());
            fixture.directory = Directory::of_customers(crowd);
        },
    );
    harness.run_steps(8);
    let button =
        |harness: &Harness<'static, Fixture>| harness.get_by_role_and_label(Role::Button, "Kunde, Kein Kunde").rect();
    harness.get_by_role_and_label(Role::Button, "Kunde, Kein Kunde").focus();
    harness.run_steps(8);
    press(&mut harness, egui::Key::Space);
    harness.run_steps(8);
    let before = button(&harness);

    let list = harness.get_by_role(Role::ListBox).rect();
    let add = harness.get_by_role_and_label(Role::Button, "Neuer Kunde …").rect();
    assert!(list.top() >= 0.0 && add.bottom() <= 500.0, "{list:?} {add:?}");
    assert_eq!(list.height(), 6.0 * MIN_TOUCH);
    for _ in 0..2 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(8);
        assert_eq!(button(&harness), before, "the sheet scrolled");
    }
    assert!(has_text(&harness, "Neuer Kunde …"), "the list closed");
}

#[rstest]
#[case::her_own(ANNA, "Anna Weber")]
#[case::of_her_booking(EntryLink::Booking(booking_id(5)), "Anna Weber")]
#[case::of_a_deleted_customer(EntryLink::Standalone(Some(customer_id(3))), "Carla Alt (gelöscht)")]
fn an_overlapping_entry_without_a_title_is_listed_by_its_customer(#[case] link: EntryLink, #[case] name: &str) {
    let other = CalendarEntry {
        link,
        ..entry(8, 1, "12:00", "12:30", "")
    };
    let mut harness = sheet("de", |dialogs| dialogs.open_new_entry(new_draft()));
    harness.state_mut().entries = vec![other];
    harness.run();

    harness.get_by_label(&format!("12:00–12:30 {name}"));
}

#[rstest]
#[case::her_own(ANNA, "Anna Weber")]
#[case::of_her_booking(EntryLink::Booking(booking_id(5)), "Anna Weber")]
#[case::of_a_deleted_customer(EntryLink::Standalone(Some(customer_id(3))), "Carla Alt (gelöscht)")]
fn the_delete_dialog_names_an_entry_without_a_title_by_the_customer_it_was_opened_with(
    #[case] link: EntryLink,
    #[case] name: &str,
) {
    let stored = CalendarEntry {
        link,
        ..titled(7, 1, "")
    };
    let mut harness = sheet("de", |dialogs| dialogs.open_edit_entry(&stored));
    if link == ANNA {
        pick_customer(
            &mut harness,
            "Kunde, Anna Weber",
            "Berta Klein, E-Mail berta@example.com",
        );
    }

    click_button(&mut harness, "Löschen");

    harness.get_by_label(&format!(
        "„{name}“ am Montag, 14. Dezember 2026 wird endgültig gelöscht."
    ));
}

const ANNAS_ROW: &str = "Anna Weber, Telefon 0170 111";

#[test]
fn the_title_of_an_entry_for_a_customer_has_their_name_as_placeholder_until_one_is_typed() {
    let mut harness = sheet("de", |dialogs| {
        dialogs.open_new_entry(EntryDraft {
            link: ANNA,
            ..new_draft()
        });
    });

    assert_eq!(placeholder_of(&harness, "Titel").as_deref(), Some("Anna Weber"));
    assert_eq!(painted_in_field(&harness, "Titel"), ["Anna Weber"]);

    type_into(&mut harness, "Titel", "Shooting");
    assert_eq!(
        painted_in_field(&harness, "Titel"),
        ["Shooting"],
        "typed text replaces the placeholder"
    );
}

#[test]
fn an_entry_without_a_customer_has_no_placeholder_and_the_one_picked_gives_it() {
    let mut harness = sheet("de", |dialogs| dialogs.open_new_entry(new_draft()));
    assert_eq!(placeholder_of(&harness, "Titel"), None);
    assert_eq!(painted_in_field(&harness, "Titel"), Vec::<String>::new());

    pick_customer(&mut harness, "Kunde, Kein Kunde", ANNAS_ROW);

    assert_eq!(placeholder_of(&harness, "Titel").as_deref(), Some("Anna Weber"));
}

/// The title is drawn above the picker: the frame of the click that picks must still show the new name.
#[test]
fn the_frame_of_the_click_that_picks_a_customer_already_shows_the_name_as_placeholder() {
    let mut harness = sheet("de", |dialogs| dialogs.open_new_entry(new_draft()));
    click_button(&mut harness, "Kunde, Kein Kunde");
    harness.get_by_role_and_label(Role::Button, ANNAS_ROW).click();

    harness.step();

    assert_eq!(placeholder_of(&harness, "Titel").as_deref(), Some("Anna Weber"));
    assert_eq!(painted_in_field(&harness, "Titel"), ["Anna Weber"]);
}
