use super::*;
use crate::booking_status;
use crate::test_support::shapes;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

/// What the test dropdown holds and what it was last asked to change to.
struct Fixture {
    selected: BookingStatus,
    picked: Option<BookingStatus>,
}

fn harness(locale: &str, selected: BookingStatus, label: bool) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 500.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            move |ui, state: &mut Fixture| {
                let field = label.then(|| ui.label("Status").id);
                let picked = show(ui, (Id::unique("status"), ui.available_width()), field, state.selected);
                if let Some(picked) = picked {
                    state.selected = picked;
                    state.picked = Some(picked);
                }
            },
            Fixture { selected, picked: None },
        );
    harness.run();
    harness
}

/// Opens the list of the only dropdown.
fn open(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
}

/// The accessible names of the dropdowns.
fn names(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_role(Role::ComboBox)
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// The names of the buttons in the open list, top to bottom.
fn items(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let mut found: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Button)
        .map(|node| (node.rect().top(), node.accesskit_node().label().unwrap_or_default()))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

const ALL_FIVE: [&str; 5] = ["Angefragt", "Bestätigt", "Bezahlt", "Abgeschlossen", "Storniert"];

#[test]
fn the_list_has_every_status_in_the_enums_order() {
    let mut harness = harness("de", BookingStatus::Confirmed, true);
    open(&mut harness);
    assert_eq!(items(&harness), ALL_FIVE);
}

#[test]
fn the_list_marks_the_selected_status() {
    let mut paid = harness("de", BookingStatus::Paid, false);
    open(&mut paid);

    let marked: Vec<String> = paid
        .query_all_by_role(Role::Button)
        .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(marked, ["Bezahlt"]);
}

#[test]
fn a_click_picks_the_status_and_reports_it_once() {
    let mut harness = harness("de", BookingStatus::Confirmed, false);
    open(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Bezahlt").click();
    harness.run();
    assert_eq!(harness.state().picked, Some(BookingStatus::Paid));

    harness.state_mut().picked = None;
    harness.run();
    assert_eq!(harness.state().picked, None, "reported once");
}

#[test]
fn the_control_is_named_by_its_label_or_else_by_the_shown_status() {
    let labelled = harness("de", BookingStatus::Done, true);
    assert_eq!(names(&labelled), ["Status"], "labelled");

    let plain = harness("de", BookingStatus::Done, false);
    assert_eq!(names(&plain), ["Abgeschlossen"], "a status");
    let english = harness("en", BookingStatus::Done, false);
    assert_eq!(names(&english), ["Done"], "in English");
}

#[test]
fn each_item_and_the_closed_control_show_the_icon_of_the_status() {
    let painted = |harness: &Harness<'static, Fixture>, glyph: &str| {
        shapes(harness)
            .into_iter()
            .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().contains(glyph)))
            .count()
    };
    let mut harness = harness("de", BookingStatus::Paid, true);
    assert_eq!(
        painted(&harness, booking_status::glyph(BookingStatus::Paid)),
        1,
        "closed"
    );
    open(&mut harness);
    for status in BookingStatus::ALL {
        let expected = usize::from(status == BookingStatus::Paid) + 1;
        assert_eq!(painted(&harness, booking_status::glyph(status)), expected, "{status:?}");
    }
}

#[test]
fn the_closed_dropdowns_accessible_value_is_the_name_alone_without_the_icon() {
    for (selected, label, expected) in [
        (BookingStatus::Confirmed, true, "Bestätigt"),
        (BookingStatus::Cancelled, false, "Storniert"),
    ] {
        let harness = harness("de", selected, label);

        let value = harness.get_by_role(Role::ComboBox).accesskit_node().value();
        assert_eq!(value.as_deref(), Some(expected));
    }
}
