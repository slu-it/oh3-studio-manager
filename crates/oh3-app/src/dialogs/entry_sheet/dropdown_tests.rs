//! Which item of a dropdown is marked as the current one, and how a time list scrolls.

use super::tests::*;
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_ui::test_support::{id, type_id};

use super::super::tests::Fixture;

/// The items of the open list that are marked as the current one.
fn marked(harness: &Harness<'static, Fixture>, items: &[&str]) -> Vec<String> {
    items
        .iter()
        .filter(|name| {
            harness
                .get_by_role_and_label(Role::Button, name)
                .accesskit_node()
                .toggled()
                == Some(Toggled::True)
        })
        .map(|name| (*name).to_owned())
        .collect()
}

#[test]
fn the_studio_list_marks_the_studio_of_the_draft() {
    let mut harness = new_sheet("de", EntryDraft::new_at(Some(id(2)), DAY, quarter(12, 0)));

    point_at(&mut harness, Role::ComboBox, "Studio");

    assert_eq!(marked(&harness, &["A", "B"]), ["B"]);
}

#[test]
fn the_type_list_marks_the_type_of_the_draft_or_none() {
    let all = ["Ohne Eintragsart", "Event", "Blockiert"];
    let mut with_type = new_draft();
    with_type.kind = Some(type_id(1));
    let mut harness = new_sheet("de", with_type);
    point_at(&mut harness, Role::ComboBox, "Eintragsart");
    assert_eq!(marked(&harness, &all), ["Event"]);

    let mut harness = new_sheet("de", new_draft());
    point_at(&mut harness, Role::ComboBox, "Eintragsart");
    assert_eq!(marked(&harness, &all), ["Ohne Eintragsart"]);
}

#[test]
fn a_time_list_marks_the_current_time_only() {
    let mut harness = new_sheet("de", new_draft());

    point_at(&mut harness, Role::ComboBox, "Beginn");

    assert_eq!(marked(&harness, &["11:45", "12:00", "12:15"]), ["12:00"]);
}

#[test]
fn a_time_list_stays_where_the_user_scrolled_it_while_it_is_open() {
    let mut harness = new_sheet("de", new_draft());
    point_at(&mut harness, Role::ComboBox, "Beginn");
    let before = harness.get_by_role_and_label(Role::Button, "12:00").rect().top();

    let list = harness.get_by_role_and_label(Role::Button, "12:00").rect().center();
    harness.hover_at(list);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: egui::vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);

    let after = harness.get_by_role_and_label(Role::Button, "12:00").rect().top();
    assert!(after > before + 50.0, "the list was pulled back: {before} -> {after}");
}
