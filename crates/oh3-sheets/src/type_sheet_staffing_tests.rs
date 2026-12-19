//! View tests of the entry type sheet's planning role radios and their info icon (the rest is in `type_sheet_tests.rs`).

use super::layer_tests::hold_frame;
use super::tests::{Fixture, harness, harness_sized, is_open};
use super::type_sheet::moved;
use super::type_sheet_tests::{is_open_edit, new_sheet};
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{StaffingRole, TypeFields, TypePattern};
use oh3_ui::style::MIN_TOUCH;
use oh3_ui::test_support::{click_button, focused_name, kind, press, type_fields, type_id, type_text};

const BINDS: &str = "Bindet eine Person aus dem Team";
const FREE: &str = "Braucht jemanden frei";
const MARKER: &str = "Nur Markierung";
const ICON: &str = "Hinweis zur Personalplanung";
const INFO: &str = "Bindet eine Person: Kalendereinträge dieser Art brauchen die ganze Zeit eine Person aus dem Team und \
danach eine Pause. Braucht jemanden frei: Kalender und Eintragsdialog warnen, wenn währenddessen alle im Dienst \
gebunden sind. Nur Markierung: blockiert nur Zeit und zählt nicht zur Planung. Personen und Pause: Einstellungen › \
Planung.";

/// The name of the radio that sets `role`.
fn name_of(role: StaffingRole) -> &'static str {
    match role {
        StaffingRole::Binds => BINDS,
        StaffingRole::NeedsFree => FREE,
        StaffingRole::Marker => MARKER,
    }
}

/// The three role radios, top to bottom, with whether each is selected.
fn radios(harness: &Harness<'static, Fixture>) -> Vec<(String, bool)> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::RadioButton)
        .filter(|node| [BINDS, FREE, MARKER].contains(&node.accesskit_node().label().unwrap_or_default().as_str()))
        .map(|node| {
            (
                node.rect().top(),
                node.accesskit_node().label().unwrap_or_default(),
                node.accesskit_node().toggled() == Some(Toggled::True),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name, on)| (name, on)).collect()
}

/// The names of the selected role radios.
fn chosen(harness: &Harness<'static, Fixture>) -> Vec<String> {
    radios(harness)
        .into_iter()
        .filter_map(|(name, on)| on.then_some(name))
        .collect()
}

fn pick_role(harness: &mut Harness<'static, Fixture>, role: StaffingRole) {
    harness.get_by_role_and_label(Role::RadioButton, name_of(role)).click();
    harness.run();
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

/// What saving Shooting (2) with stripes and the role `staffing` sends.
fn update(staffing: StaffingRole) -> StoreCommand {
    StoreCommand::UpdateType(
        type_id(2),
        TypeFields {
            staffing,
            ..type_fields("Shooting", TypePattern::Stripes, false)
        },
    )
}

#[test]
fn the_three_radios_are_the_children_of_a_group_named_staffing_and_the_swatches_are_not() {
    let harness = new_sheet();

    let names = group_radios(&harness);

    let mut expected = vec![BINDS.to_owned(), FREE.to_owned(), MARKER.to_owned()];
    expected.sort();
    assert_eq!(names, expected);
}

/// The names of the radio buttons inside the one radio group, sorted. Each radio sits in a scope of its own (the id that
/// keeps the focus), so they are the group's descendants, not its children.
fn group_radios(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let group = harness.get_by_role(Role::RadioGroup);
    let mut names = Vec::new();
    let mut todo: Vec<_> = group.accesskit_node().children().collect();
    while let Some(node) = todo.pop() {
        if node.role() == Role::RadioButton {
            names.push(node.label().unwrap_or_default());
        }
        todo.extend(node.children());
    }
    names.sort();
    names
}

#[test]
fn the_group_is_named_staffing_in_english() {
    let mut harness = harness("en", Dialogs::open_new_type);
    harness.run();

    let group = harness.get_by_role(Role::RadioGroup);
    assert_eq!(group.accesskit_node().label().as_deref(), Some("Staffing"));
}

#[test]
fn the_sheet_opens_unscrolled_even_after_an_earlier_one_scrolled_down_to_the_last_radio() {
    let mut harness = sheet_in(egui::vec2(800.0, 500.0));
    let field = harness.get_by_role(Role::TextInput).rect();
    for _ in 0..8 {
        press(&mut harness, egui::Key::Tab);
    }
    harness.run_steps(5);
    assert_ne!(
        harness.get_by_role(Role::TextInput).rect(),
        field,
        "setup: the first sheet did not scroll"
    );
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open(&harness, "Neue Eintragsart"), "setup");

    harness.state_mut().dialogs.open_new_type();
    harness.run_steps(5);

    assert_eq!(harness.get_by_role(Role::TextInput).rect(), field);
}

#[test]
fn the_radios_are_one_under_the_other_in_the_order_binds_free_marker_under_their_label() {
    let harness = new_sheet();

    let names: Vec<String> = radios(&harness).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, [BINDS, FREE, MARKER]);
    let label = harness.get_by_role_and_label(Role::Label, "Personalplanung").rect();
    let mut top = label.bottom();
    for name in [BINDS, FREE, MARKER] {
        let rect = harness.get_by_role_and_label(Role::RadioButton, name).rect();
        assert!(rect.top() >= top - 1.0, "{name} {rect:?} not below {top}");
        top = rect.bottom();
    }
}

#[rstest::rstest]
#[case::new(new_sheet(), StaffingRole::NeedsFree)]
#[case::edit_of_a_binding_one(editing(StaffingRole::Binds), StaffingRole::Binds)]
#[case::edit_of_one_needing_somebody_free(editing(StaffingRole::NeedsFree), StaffingRole::NeedsFree)]
#[case::edit_of_a_marker(editing(StaffingRole::Marker), StaffingRole::Marker)]
fn exactly_the_types_role_is_selected_and_a_new_type_needs_somebody_free(
    #[case] harness: Harness<'static, Fixture>,
    #[case] role: StaffingRole,
) {
    assert_eq!(chosen(&harness), [name_of(role)]);
}

#[rstest::rstest]
#[case::binds(StaffingRole::Binds)]
#[case::free(StaffingRole::NeedsFree)]
#[case::marker(StaffingRole::Marker)]
fn a_click_on_a_radio_and_save_add_the_type_with_that_role(#[case] role: StaffingRole) {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");

    pick_role(&mut harness, role);
    assert_eq!(chosen(&harness), [name_of(role)], "selected");
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::AddType(TypeFields {
            staffing: role,
            ..type_fields("Umbau", TypePattern::Plain, false)
        })]
    );
}

#[rstest::rstest]
#[case::binds(StaffingRole::Binds)]
#[case::free(StaffingRole::NeedsFree)]
#[case::marker(StaffingRole::Marker)]
fn a_click_on_a_radio_and_save_update_a_type_that_had_another_role(#[case] role: StaffingRole) {
    let before = if role == StaffingRole::Binds {
        StaffingRole::Marker
    } else {
        StaffingRole::Binds
    };
    let mut harness = editing(before);

    pick_role(&mut harness, role);
    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, [update(role)]);
}

#[rstest::rstest]
#[case::binds(StaffingRole::Binds)]
#[case::free(StaffingRole::NeedsFree)]
#[case::marker(StaffingRole::Marker)]
fn choosing_the_types_own_role_again_and_saving_sends_nothing(#[case] role: StaffingRole) {
    let mut harness = editing(role);

    pick_role(&mut harness, role);
    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open_edit(&harness), "still open");
}

#[test]
fn cancel_after_choosing_another_role_sends_nothing_and_closes_the_sheet() {
    let mut harness = editing(StaffingRole::Binds);

    pick_role(&mut harness, StaffingRole::Marker);
    click_button(&mut harness, "Abbrechen");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open_edit(&harness), "still open");
}

#[test]
fn the_next_sheet_starts_with_the_types_role_not_the_dropped_choice() {
    let mut harness = editing(StaffingRole::Binds);
    pick_role(&mut harness, StaffingRole::Marker);
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open_edit(&harness), "setup");

    harness.state_mut().dialogs.open_new_type();
    harness.run();

    assert_eq!(chosen(&harness), [FREE]);
}

#[rstest::rstest]
#[case::binds(StaffingRole::Binds)]
#[case::free(StaffingRole::NeedsFree)]
#[case::marker(StaffingRole::Marker)]
fn space_on_a_focused_radio_selects_it_and_the_focus_stays_on_it(#[case] role: StaffingRole) {
    let mut harness = editing(if role == StaffingRole::Marker {
        StaffingRole::Binds
    } else {
        StaffingRole::Marker
    });
    harness.get_by_role_and_label(Role::RadioButton, name_of(role)).focus();
    harness.run();

    press(&mut harness, egui::Key::Space);

    assert_eq!(chosen(&harness), [name_of(role)], "selected");
    assert_eq!(focused_name(&harness).as_deref(), Some(name_of(role)), "focus");
}

#[rstest::rstest]
#[case::radio(Role::RadioButton, FREE)]
#[case::info_icon(Role::Button, ICON)]
fn enter_with_a_radio_or_the_icon_focused_does_not_save(#[case] role: Role, #[case] name: &str) {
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
fn the_radios_and_the_icon_are_touch_targets() {
    let harness = new_sheet();

    for rect in [BINDS, FREE, MARKER]
        .map(|name| harness.get_by_role_and_label(Role::RadioButton, name).rect())
        .into_iter()
        .chain([harness.get_by_role_and_label(Role::Button, ICON).rect()])
    {
        assert!(rect.height() >= MIN_TOUCH && rect.width() >= MIN_TOUCH, "{rect:?}");
    }
}

#[test]
fn the_icon_sits_right_of_the_label_on_its_row() {
    let harness = new_sheet();

    let label = harness.get_by_role_and_label(Role::Label, "Personalplanung").rect();
    let icon = harness.get_by_role_and_label(Role::Button, ICON).rect();
    assert_eq!(icon.center().y, label.center().y, "same row");
    assert!(
        icon.left() < label.right() + 12.0 && icon.right() > label.right(),
        "icon {icon:?} not at the right end of {label:?}"
    );
}

#[test]
fn a_click_on_the_icon_shows_its_text_in_a_popup_and_selects_no_role() {
    let mut harness = new_sheet();

    harness.get_by_role_and_label(Role::Button, ICON).click();
    harness.run_steps(10);

    harness.get_by_label(INFO);
    assert_eq!(chosen(&harness), [FREE]);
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

/// A sheet in a window of `size`, as the harness shows it after its frames.
fn sheet_in(size: egui::Vec2) -> Harness<'static, Fixture> {
    let mut harness = harness_sized("de", size, Dialogs::open_new_type);
    harness.run();
    harness
}

#[test]
fn in_an_800_by_500_window_the_title_and_the_buttons_lie_inside_it() {
    let harness = sheet_in(egui::vec2(800.0, 500.0));

    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0));
    let title = harness.get_by_label("Neue Eintragsart").rect();
    assert!(screen.contains_rect(title), "title {title:?} not inside {screen:?}");
    for name in ["Abbrechen", "Speichern"] {
        let rect = harness.get_by_role_and_label(Role::Button, name).rect();
        assert!(screen.contains_rect(rect), "{name} {rect:?} not inside {screen:?}");
    }
}

#[test]
fn in_a_short_window_the_sheet_fills_the_height_the_window_leaves_it() {
    let harness = sheet_in(egui::vec2(800.0, 500.0));

    let title = harness.get_by_label("Neue Eintragsart").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    // 16 between the window and the sheet and 20 of padding inside it.
    assert!((title.top() - 36.0).abs() < 1.5, "title {title:?}");
    assert!((cancel.bottom() - 464.0).abs() < 1.5, "Cancel {cancel:?}");
}

#[test]
fn in_a_very_short_window_the_fields_keep_three_touch_targets_of_height() {
    let harness = sheet_in(egui::vec2(800.0, 250.0));

    let title = harness.get_by_label("Neue Eintragsart").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let between = cancel.top() - title.bottom();
    assert!((161.0..=163.0).contains(&between), "{between}");
}

#[test]
fn tab_to_the_marker_radio_in_an_800_by_500_window_scrolls_it_between_the_title_and_the_buttons() {
    let mut harness = sheet_in(egui::vec2(800.0, 500.0));
    for _ in 0..8 {
        press(&mut harness, egui::Key::Tab);
    }
    assert_eq!(focused_name(&harness).as_deref(), Some(MARKER), "setup");
    harness.run_steps(5);

    let radio = harness.get_by_role_and_label(Role::RadioButton, MARKER).rect();
    let title = harness.get_by_label("Neue Eintragsart").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert!(
        radio.top() >= title.bottom() && radio.bottom() <= cancel.top(),
        "radio {radio:?} not between the title {title:?} and Cancel {cancel:?}"
    );
    assert!(
        cancel.bottom() <= 500.0 && title.top() >= 0.0,
        "buttons or title outside the window"
    );
}

#[test]
fn in_the_apps_default_window_every_field_shows_and_tabbing_to_the_last_radio_scrolls_nothing() {
    let mut harness = sheet_in(egui::vec2(1200.0, 800.0));
    let marker = |h: &Harness<'static, Fixture>| h.get_by_role_and_label(Role::RadioButton, MARKER).rect();
    let before = marker(&harness);
    let title = harness.get_by_label("Neue Eintragsart").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let field = harness.get_by_role(Role::TextInput).rect();
    assert!(field.top() >= title.bottom(), "field {field:?}");
    assert!(
        before.bottom() <= cancel.top(),
        "marker {before:?} below Cancel {cancel:?}"
    );

    for _ in 0..8 {
        press(&mut harness, egui::Key::Tab);
    }
    harness.run_steps(5);

    assert_eq!(focused_name(&harness).as_deref(), Some(MARKER), "setup");
    assert_eq!(marker(&harness), before, "scrolled");
    assert_eq!(harness.get_by_role(Role::TextInput).rect(), field, "scrolled");
}

#[test]
fn the_radios_and_their_info_speak_english() {
    let mut harness = harness("en", Dialogs::open_new_type);
    harness.run();

    assert_eq!(
        group_radios(&harness),
        ["Marker only", "Needs a team member", "Needs someone free"]
    );
    let icon = harness.get_by_role_and_label(Role::Button, "About staffing");
    assert_eq!(
        icon.accesskit_node().description().as_deref(),
        Some(
            "Needs a team member: calendar entries of this type need a team member the whole time, then a break. Needs \
someone free: the calendar and the entry sheet warn when everybody working is bound meanwhile. Marker only: only \
blocks time and is left out of the planning. People and break: Configuration › Planning."
        )
    );
}

#[rstest::rstest]
#[case::the_same(100.0, 100.0, false)]
#[case::half_a_point_more(100.0, 100.5, false)]
#[case::half_a_point_less(100.5, 100.0, false)]
#[case::a_little_more(100.0, 100.6, true)]
#[case::a_little_less(100.6, 100.0, true)]
fn a_height_counts_as_changed_from_more_than_half_a_point(#[case] last: f32, #[case] now: f32, #[case] changed: bool) {
    assert_eq!(moved(last, now), changed);
}
