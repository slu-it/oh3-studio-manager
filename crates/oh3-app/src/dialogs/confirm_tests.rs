//! View tests of the delete confirmation and of the button row it shares with the sheet, on a bare [`Dialogs`] with a
//! recording `send` (the harness is in `tests.rs`).

use super::tests::{Fixture, assert_button_row, assert_disjoint, harness, harness_sized, is_open};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::TypePattern;
use oh3_ui::style;
use oh3_ui::test_support::{click_button, id, kind, press, shapes, studio, type_id};

fn asking() -> Harness<'static, Fixture> {
    harness("de", |d| d.ask_delete(&studio(7, "Studio A")))
}

const DELETE_TITLE: &str = "Studio löschen?";

/// The colour `text` was painted in.
fn text_color(harness: &Harness<'static, Fixture>, text: &str) -> egui::Color32 {
    let found = shapes(harness).into_iter().find_map(|shape| match shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.job.sections[0].format.color),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{text} not painted"))
}

#[test]
fn the_dialog_names_the_studio_and_warns_it_cannot_be_undone() {
    let harness = asking();

    assert!(is_open(&harness, DELETE_TITLE), "title");
    harness.get_by_label("„Studio A“ wird endgültig gelöscht. Das kann nicht rückgängig gemacht werden.");
}

#[test]
fn opening_the_dialog_asks_for_the_studios_entry_count_once() {
    let mut harness = asking();

    harness.run();
    harness.run();

    assert_eq!(harness.state().counted, [CountOf::Studio(id(7))]);
}

/// The studio dialog after the app reported `count`.
fn with_count(count: Option<(CountOf, u64)>) -> Harness<'static, Fixture> {
    let mut harness = asking();
    harness.state_mut().count = count;
    harness.run();
    harness
}

#[rstest::rstest]
#[case::one(1, Some("Sein 1 Kalendereintrag wird mit gelöscht."))]
#[case::many(12, Some("Seine 12 Kalendereinträge werden mit gelöscht."))]
#[case::none(0, None)]
fn the_dialog_says_how_many_entries_go_with_the_studio(#[case] n: u64, #[case] line: Option<&str>) {
    let harness = with_count(Some((CountOf::Studio(id(7)), n)));

    for text in [
        "Sein 1 Kalendereintrag wird mit gelöscht.",
        "Seine 12 Kalendereinträge werden mit gelöscht.",
    ] {
        assert_eq!(harness.query_by_label(text).is_some(), line == Some(text), "{text}");
    }
    if line.is_none() {
        assert!(
            harness.query_by_label_contains("mit gelöscht").is_none(),
            "a line for no entries"
        );
    }
}

#[rstest::rstest]
#[case::another_studio(CountOf::Studio(id(8)))]
#[case::a_type_with_the_same_number(CountOf::Type(oh3_core::EntryTypeId(uuid::Uuid::from_u128(7))))]
fn a_count_of_something_else_is_ignored(#[case] of: CountOf) {
    let harness = with_count(Some((of, 5)));

    assert!(
        harness
            .query_by_label_contains("Kalendereinträge werden mit gelöscht")
            .is_none()
    );
}

#[test]
fn the_count_line_is_in_english() {
    let mut harness = harness("en", |d| d.ask_delete(&studio(7, "Studio A")));
    harness.state_mut().count = Some((CountOf::Studio(id(7)), 1));
    harness.run();

    harness.get_by_label("Its 1 calendar entry will be deleted too.");
}

#[test]
fn deleting_sends_the_delete_command_and_closes_the_dialog() {
    let mut harness = asking();

    click_button(&mut harness, "Löschen");

    assert_eq!(harness.state().sent, [StoreCommand::Delete(id(7))]);
    assert!(!is_open(&harness, DELETE_TITLE), "still open");
}

#[test]
fn escape_closes_the_dialog_without_a_command() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Escape);

    assert!(!is_open(&harness, DELETE_TITLE), "still open");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn the_cancel_button_closes_the_dialog_without_a_command() {
    let mut harness = asking();

    click_button(&mut harness, "Abbrechen");

    assert!(!is_open(&harness, DELETE_TITLE), "still open");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn enter_does_nothing_because_no_button_has_focus() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, DELETE_TITLE), "closed");
}

#[test]
fn a_click_outside_the_dialog_keeps_it_open() {
    let mut harness = asking();
    let corner = egui::pos2(5.0, 5.0);

    harness.hover_at(corner);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: corner,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert!(is_open(&harness, DELETE_TITLE), "closed");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn cancel_is_emphasised() {
    let harness = asking();
    let visuals = egui::Visuals::dark();

    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let emphasised = shapes(&harness).into_iter().any(|shape| {
        matches!(shape, egui::Shape::Rect(rect) if rect.fill == visuals.selection.bg_fill && rect.rect.contains_rect(cancel.shrink(2.0)))
    });
    assert!(emphasised, "no emphasised fill behind Cancel");
}

#[rstest::rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn delete_is_in_the_destructive_colour(#[case] theme: egui::Theme) {
    let mut harness = asking();
    harness.ctx.set_theme(theme);
    harness.run();

    assert_eq!(
        text_color(&harness, "Löschen"),
        style::destructive(&harness.ctx.style_of(theme).visuals)
    );
}

#[rstest::rstest]
fn the_dialog_buttons_are_touch_sized_and_right_aligned_delete_last(
    #[values(("de", "Abbrechen", "Löschen", DELETE_TITLE, "„Studio A“ wird endgültig gelöscht. Das kann nicht rückgängig gemacht werden."), ("en", "Cancel", "Delete", "Delete studio?", "\"Studio A\" will be deleted permanently. This cannot be undone."))]
    texts: (&str, &str, &str, &str, &str),
    #[values(egui::vec2(800.0, 500.0), egui::vec2(1200.0, 800.0))] size: egui::Vec2,
) {
    let (locale, cancel, delete, title, text) = texts;
    let harness = harness_sized(locale, size, |d| d.ask_delete(&studio(7, "Studio A")));

    let title = harness.get_by_label(title).rect();
    let text = harness.get_by_label(text).rect();
    let cancel = harness.get_by_role_and_label(Role::Button, cancel).rect();
    let delete = harness.get_by_role_and_label(Role::Button, delete).rect();
    let centre = size.x / 2.0;
    assert_button_row(cancel, delete, text, centre - 180.0, centre + 180.0);
    assert_disjoint(&[("title", title), ("text", text), ("Cancel", cancel), ("Delete", delete)]);
    assert!(
        cancel.width() >= 128.0 && delete.width() >= 128.0,
        "{cancel:?} {delete:?}"
    );
    assert!(cancel.height() >= style::MIN_TOUCH && delete.height() >= style::MIN_TOUCH);
}

#[test]
fn the_dialog_speaks_english() {
    let harness = harness("en", |d| d.ask_delete(&studio(7, "Studio A")));

    harness.get_by_label("Delete studio?");
    harness.get_by_label("\"Studio A\" will be deleted permanently. This cannot be undone.");
    harness.get_by_role_and_label(Role::Button, "Delete");
    harness.get_by_role_and_label(Role::Button, "Cancel");
}

#[test]
fn the_dialog_is_400_wide() {
    let harness = asking();

    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    assert!((delete.right() - 580.0).abs() < 1.0, "{delete:?}");
}

#[test]
fn tab_then_enter_cancels_because_cancel_is_first_in_focus_order() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Tab);
    assert!(
        harness.get_by_role_and_label(Role::Button, "Abbrechen").is_focused(),
        "Cancel not focused"
    );
    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, DELETE_TITLE), "Enter on Cancel should close it");
}

#[test]
fn a_button_with_a_long_label_grows_instead_of_sticking_out() {
    rust_i18n::set_locale("en");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 300.0))
        .with_context_setup(style::apply)
        .build_ui(|ui| {
            ui.set_width(500.0);
            let cancel = buttons::Choice::new("Cancel", buttons::Look::Plain);
            let action = buttons::Choice::new("An action label of forty characters!!", buttons::Look::Emphasised);
            buttons::button_row(ui, &cancel, &action);
        });
    harness.run();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    let action = harness
        .get_by_role_and_label(Role::Button, "An action label of forty characters!!")
        .rect();
    assert!(action.width() > 128.0, "{action:?}");
    assert!(action.right() <= 500.0 + 8.0 + 1.0, "action {action:?} sticks out");
    assert!(cancel.left() >= 8.0 - 1.0, "Cancel {cancel:?} sticks out left");
    assert!(cancel.right() < action.left(), "{cancel:?} {action:?}");
}

#[test]
fn buttons_wider_than_the_row_overflow_to_the_right_not_the_left() {
    rust_i18n::set_locale("en");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 300.0))
        .with_context_setup(style::apply)
        .build_ui(|ui| {
            ui.set_width(400.0);
            let cancel = buttons::Choice::new("Cancel", buttons::Look::Plain);
            let action = buttons::Choice::new("An action label of forty characters!!", buttons::Look::Plain);
            buttons::button_row(ui, &cancel, &action);
        });
    harness.run();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    // The row starts at the panel's margin (8 pt), as in the test above.
    assert!((cancel.left() - 8.0).abs() < 1.0, "Cancel {cancel:?} left of the row");
}

// The entry type dialog.

const TYPE_TITLE: &str = "Eintragsart löschen?";

fn asking_type() -> Harness<'static, Fixture> {
    harness("de", |d| d.ask_delete_type(&kind(7, "Ärger", TypePattern::Plain)))
}

fn type_with_count(count: Option<(CountOf, u64)>) -> Harness<'static, Fixture> {
    let mut harness = asking_type();
    harness.state_mut().count = count;
    harness.run();
    harness
}

#[test]
fn the_type_dialog_names_the_type_and_asks_for_its_count_once() {
    let mut harness = asking_type();
    harness.run();
    harness.run();

    assert!(is_open(&harness, TYPE_TITLE), "title");
    harness.get_by_label("„Ärger“ wird endgültig gelöscht.");
    assert_eq!(harness.state().counted, [CountOf::Type(type_id(7))]);
}

#[rstest::rstest]
#[case::none(0, "Kein Kalendereintrag nutzt diese Eintragsart.")]
#[case::one(1, "1 Kalendereintrag verliert seine Eintragsart.")]
#[case::many(12, "12 Kalendereinträge verlieren ihre Eintragsart.")]
fn the_type_dialog_says_how_many_entries_lose_the_type(#[case] n: u64, #[case] line: &str) {
    let harness = type_with_count(Some((CountOf::Type(type_id(7)), n)));

    harness.get_by_label(line);
}

#[rstest::rstest]
#[case::not_arrived(None)]
#[case::another_type(Some((CountOf::Type(type_id(8)), 5)))]
#[case::a_studio_with_the_same_number(Some((CountOf::Studio(id(7)), 5)))]
fn the_type_dialog_has_no_count_line_before_its_own_count_arrives(#[case] count: Option<(CountOf, u64)>) {
    let harness = type_with_count(count);

    for text in [
        "Kein Kalendereintrag",
        "Kalendereintrag verliert",
        "Kalendereinträge verlieren",
    ] {
        assert!(harness.query_by_label_contains(text).is_none(), "{text}");
    }
}

#[test]
fn deleting_a_type_sends_delete_type_and_closes_the_dialog() {
    let mut harness = asking_type();

    click_button(&mut harness, "Löschen");

    assert_eq!(harness.state().sent, [StoreCommand::DeleteType(type_id(7))]);
    assert!(!is_open(&harness, TYPE_TITLE), "still open");
}

#[test]
fn cancelling_the_type_dialog_with_a_button_or_escape_sends_nothing() {
    let mut harness = asking_type();
    click_button(&mut harness, "Abbrechen");
    assert!(!is_open(&harness, TYPE_TITLE), "still open after Cancel");
    let mut harness = asking_type();
    press(&mut harness, egui::Key::Escape);

    assert!(!is_open(&harness, TYPE_TITLE), "still open after Escape");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn the_type_dialog_speaks_english() {
    let mut harness = harness("en", |d| d.ask_delete_type(&kind(7, "Ärger", TypePattern::Plain)));
    harness.state_mut().count = Some((CountOf::Type(type_id(7)), 1));
    harness.run();

    harness.get_by_label("Delete entry type?");
    harness.get_by_label("\"Ärger\" will be deleted permanently.");
    harness.get_by_label("1 calendar entry will lose its entry type.");
}

#[rstest::rstest]
#[case::studio_with_entries(false, 3)]
#[case::type_with_none(true, 0)]
#[case::type_with_entries(true, 3)]
fn the_buttons_do_not_move_when_the_count_line_arrives(#[case] of_type: bool, #[case] n: u64) {
    let (mut harness, of) = if of_type {
        (asking_type(), CountOf::Type(type_id(7)))
    } else {
        (asking(), CountOf::Studio(id(7)))
    };
    let before = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();

    harness.state_mut().count = Some((of, n));
    harness.run();

    let after = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert_eq!(after, before, "the buttons moved when the count arrived");
}
