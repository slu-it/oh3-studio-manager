//! View tests of the entry type sheet's "needs a team member" checkbox and its info icon (the rest is in
//! `type_sheet_tests.rs`).

use super::layer_tests::hold_frame;
use super::tests::{Fixture, harness, is_open};
use super::type_sheet_tests::{is_open_edit, new_sheet};
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{StaffingRole, TypeFields, TypePattern};
use oh3_ui::style::MIN_TOUCH;
use oh3_ui::test_support::{click_button, focused_name, kind, press, type_fields, type_id, type_text};

const BOX: &str = "Bindet eine Person aus dem Team";
const ICON: &str = "Hinweis zur Person aus dem Team";
const INFO: &str = "Kalendereinträge dieser Art brauchen die ganze Zeit eine Person aus dem Team und danach eine Pause. \
Kalender und Eintragsdialog warnen, wenn dafür nicht genug Personen im Dienst sind (Einstellungen › Planung).";

fn ticked(harness: &Harness<'static, Fixture>) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, BOX)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// The sheet editing Shooting (2) with the planning role `staffing`.
fn editing(staffing: StaffingRole) -> Harness<'static, Fixture> {
    let edited = EntryType {
        staffing,
        ..kind(2, "Shooting", TypePattern::Stripes)
    };
    let mut harness = harness("de", |d| d.open_edit_type(&edited));
    harness.run();
    harness
}

/// The sheet editing Shooting (2), binding a team member or needing somebody free.
fn editing_flagged(binds: bool) -> Harness<'static, Fixture> {
    editing(if binds {
        StaffingRole::Binds
    } else {
        StaffingRole::NeedsFree
    })
}

#[rstest::rstest]
#[case::new(new_sheet(), false)]
#[case::edit_of_a_plain_one(editing_flagged(false), false)]
#[case::edit_of_a_flagged_one(editing_flagged(true), true)]
#[case::edit_of_a_marker(editing(StaffingRole::Marker), false)]
fn the_checkbox_starts_with_the_types_flag_and_unticked_on_a_new_type(
    #[case] harness: Harness<'static, Fixture>,
    #[case] expected: bool,
) {
    assert_eq!(ticked(&harness), expected);
}

#[test]
fn space_on_the_focused_checkbox_ticks_and_unticks_it() {
    let mut harness = new_sheet();
    harness.get_by_role_and_label(Role::CheckBox, BOX).focus();
    harness.run();

    press(&mut harness, egui::Key::Space);
    assert!(ticked(&harness), "ticked");
    press(&mut harness, egui::Key::Space);
    assert!(!ticked(&harness), "unticked");
}

#[test]
fn a_click_on_the_checkbox_and_save_add_the_type_with_the_flag() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");

    harness.get_by_role_and_label(Role::CheckBox, BOX).click();
    harness.run();
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::AddType(type_fields("Umbau", TypePattern::Plain, true))]
    );
}

#[test]
fn ticking_only_the_flag_of_an_edit_sends_the_update() {
    let mut harness = editing_flagged(false);

    harness.get_by_role_and_label(Role::CheckBox, BOX).click();
    harness.run();
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(
            type_id(2),
            type_fields("Shooting", TypePattern::Stripes, true)
        )]
    );
}

// Until the sheet offers the three roles (ADR 0023), the box sets Binds when ticked and NeedsFree when unticked, and a
// role the box was not touched for is kept: a Marker type renamed stays a Marker.
#[rstest::rstest]
#[case::a_binding_one_unticked(StaffingRole::Binds, 1, StaffingRole::NeedsFree)]
#[case::a_marker_ticked(StaffingRole::Marker, 1, StaffingRole::Binds)]
#[case::a_marker_ticked_and_unticked(StaffingRole::Marker, 2, StaffingRole::NeedsFree)]
#[case::a_marker_untouched(StaffingRole::Marker, 0, StaffingRole::Marker)]
fn the_checkbox_sets_the_role_and_an_untouched_one_keeps_it(
    #[case] before: StaffingRole,
    #[case] clicks: usize,
    #[case] after: StaffingRole,
) {
    let mut harness = editing(before);
    type_text(&mut harness, " 2");

    for _ in 0..clicks {
        harness.get_by_role_and_label(Role::CheckBox, BOX).click();
        harness.run();
    }
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(
            type_id(2),
            TypeFields {
                staffing: after,
                ..type_fields("Shooting 2", TypePattern::Stripes, false)
            }
        )]
    );
}

#[test]
fn saving_an_edit_whose_flag_is_unchanged_sends_nothing() {
    let mut harness = editing_flagged(true);

    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open_edit(&harness), "still open");
}

#[rstest::rstest]
#[case::checkbox(Role::CheckBox, BOX)]
#[case::info_icon(Role::Button, ICON)]
fn enter_with_the_checkbox_or_the_icon_focused_does_not_save(#[case] role: Role, #[case] name: &str) {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");
    harness.get_by_role_and_label(role, name).focus();
    harness.run();
    assert_eq!(focused_name(&harness).as_deref(), Some(name), "setup");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, "Neue Eintragsart"), "closed");
}

#[test]
fn the_checkbox_and_the_icon_are_touch_targets() {
    let harness = new_sheet();

    for rect in [
        harness.get_by_role_and_label(Role::CheckBox, BOX).rect(),
        harness.get_by_role_and_label(Role::Button, ICON).rect(),
    ] {
        assert!(rect.height() >= MIN_TOUCH && rect.width() >= MIN_TOUCH, "{rect:?}");
    }
}

#[test]
fn the_icon_sits_right_of_the_checkboxs_text_on_its_row() {
    let harness = new_sheet();

    let checkbox = harness.get_by_role_and_label(Role::CheckBox, BOX).rect();
    let icon = harness.get_by_role_and_label(Role::Button, ICON).rect();
    assert_eq!(icon.center().y, checkbox.center().y, "same row");
    assert!(
        icon.left() < checkbox.right() + 12.0 && icon.right() > checkbox.right(),
        "icon {icon:?} not at the right end of {checkbox:?}"
    );
}

#[test]
fn a_click_on_the_icon_shows_its_text_in_a_popup_and_does_not_tick_the_box() {
    let mut harness = new_sheet();

    harness.get_by_role_and_label(Role::Button, ICON).click();
    harness.run_steps(10);

    harness.get_by_label(INFO);
    assert!(!ticked(&harness), "ticked by the icon");
}

#[test]
fn the_icon_names_its_text_for_a_screen_reader() {
    let harness = new_sheet();

    let icon = harness.get_by_role_and_label(Role::Button, ICON);
    assert_eq!(icon.accesskit_node().description().as_deref(), Some(INFO));
}

#[test]
fn escape_closes_the_icons_popup_first_and_then_the_sheet() {
    let mut harness = new_sheet();
    harness.get_by_role_and_label(Role::Button, ICON).click();
    harness.run_steps(10);
    assert!(egui::Popup::is_any_open(&harness.ctx), "setup");

    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(5);
    assert!(!egui::Popup::is_any_open(&harness.ctx), "popup still open");
    assert!(is_open(&harness, "Neue Eintragsart"), "sheet closed with the popup");

    harness.key_up(egui::Key::Escape);
    harness.run();
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open(&harness, "Neue Eintragsart"), "sheet still open");
}

#[test]
fn ticking_the_box_does_not_move_the_buttons() {
    let mut harness = new_sheet();
    let before = harness.get_by_role_and_label(Role::Button, "Speichern").rect();

    harness.get_by_role_and_label(Role::CheckBox, BOX).click();
    harness.run();

    assert!(ticked(&harness), "setup");
    assert_eq!(harness.get_by_role_and_label(Role::Button, "Speichern").rect(), before);
}

#[test]
fn the_checkbox_and_its_info_speak_english() {
    let mut harness = harness("en", Dialogs::open_new_type);
    harness.run();

    harness.get_by_role_and_label(Role::CheckBox, "Needs a team member");
    harness
        .get_by_role_and_label(Role::Button, "About the team member")
        .click();
    harness.run_steps(10);
    harness.get_by_label(
        "Calendar entries of this type need a team member the whole time, then a break. The calendar and the entry \
sheet warn when there are not enough people working for that (Configuration › Planning).",
    );
}
