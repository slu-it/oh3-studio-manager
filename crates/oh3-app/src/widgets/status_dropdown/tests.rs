use super::*;
use crate::booking_status;
use crate::test_support::shapes;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

/// What the test dropdown holds and what it was last asked to change to.
#[derive(Default)]
struct Fixture {
    selected: Option<BookingStatus>,
    picked: Option<Choice>,
}

fn harness(
    locale: &str,
    selected: Option<BookingStatus>,
    any: Option<&'static str>,
    label: bool,
) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 500.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            move |ui, state: &mut Fixture| {
                let field = label.then(|| ui.label("Status").id);
                let picked = show(
                    ui,
                    (Id::unique("status"), ui.available_width()),
                    field,
                    state.selected,
                    any,
                );
                if let Some(picked) = picked {
                    state.selected = match picked {
                        Choice::Any => None,
                        Choice::Status(status) => Some(status),
                    };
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
fn the_list_has_every_status_in_the_enums_order_and_a_first_item_for_no_filter_only_if_asked_for() {
    let mut with_any = harness("de", None, Some("Alle Status"), false);
    open(&mut with_any);
    let mut expected = vec!["Alle Status"];
    expected.extend(ALL_FIVE);
    assert_eq!(items(&with_any), expected);

    let mut without = harness("de", Some(BookingStatus::Confirmed), None, true);
    open(&mut without);
    assert_eq!(items(&without), ALL_FIVE);
}

#[test]
fn the_list_marks_the_selected_status_or_the_no_filter_item() {
    let marked = |harness: &Harness<'static, Fixture>| -> Vec<String> {
        harness
            .query_all_by_role(Role::Button)
            .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
            .map(|node| node.accesskit_node().label().unwrap_or_default())
            .collect()
    };
    let mut paid = harness("de", Some(BookingStatus::Paid), Some("Alle Status"), false);
    open(&mut paid);
    assert_eq!(marked(&paid), ["Bezahlt"]);

    let mut none = harness("de", None, Some("Alle Status"), false);
    open(&mut none);
    assert_eq!(marked(&none), ["Alle Status"]);
}

#[test]
fn a_click_picks_the_status_or_none_and_reports_it_once() {
    let mut harness = harness("de", None, Some("Alle Status"), false);
    open(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Bezahlt").click();
    harness.run();
    assert_eq!(harness.state().picked, Some(Choice::Status(BookingStatus::Paid)));

    harness.state_mut().picked = None;
    harness.run();
    assert_eq!(harness.state().picked, None, "reported once");

    open(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Alle Status").click();
    harness.run();
    assert_eq!(harness.state().picked, Some(Choice::Any));
}

#[test]
fn the_control_is_named_by_its_label_or_else_by_the_shown_text() {
    let labelled = harness("de", Some(BookingStatus::Done), None, true);
    assert_eq!(names(&labelled), ["Status"], "labelled");

    let plain = harness("de", Some(BookingStatus::Done), Some("Alle Status"), false);
    assert_eq!(names(&plain), ["Abgeschlossen"], "a status");
    let none = harness("en", None, Some("All statuses"), false);
    assert_eq!(names(&none), ["All statuses"], "none");
}

#[test]
fn each_item_and_the_closed_control_show_the_icon_of_the_status() {
    let painted = |harness: &Harness<'static, Fixture>, glyph: &str| {
        shapes(harness)
            .into_iter()
            .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().contains(glyph)))
            .count()
    };
    let mut harness = harness("de", Some(BookingStatus::Paid), None, true);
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
    for (selected, any, label, expected) in [
        (Some(BookingStatus::Confirmed), None, true, "Bestätigt"),
        (Some(BookingStatus::Cancelled), Some("Alle Status"), false, "Storniert"),
        (None, Some("Alle Status"), false, "Alle Status"),
    ] {
        let harness = harness("de", selected, any, label);

        let value = harness.get_by_role(Role::ComboBox).accesskit_node().value();
        assert_eq!(value.as_deref(), Some(expected));
    }
}
