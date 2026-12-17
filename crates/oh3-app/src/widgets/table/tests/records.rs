//! Tests that a row stands for its record when the list changes under the user's hands.

use super::*;

/// The narrow table with the records 0 to 99.
fn hundred() -> Harness<'static, State> {
    table(
        NARROW,
        State {
            records: Some((0..100).collect()),
            ..State::default()
        },
    )
}

/// Presses the button `name` of record 2 in row 2, shows `records` instead, and releases where it was pressed.
fn press_and_change(name: &str, records: Vec<usize>) -> Vec<Outcome<char>> {
    let mut harness = hundred();
    let pos = button(&harness, name).center();

    pointer_button(&mut harness, pos, true);
    harness.state_mut().records = Some(records);
    harness.run();
    pointer_button(&mut harness, pos, false);

    harness.state().outcomes.clone()
}

#[rstest]
#[case::row("Name 2, 02", RowAction::Open)]
#[case::pencil("Edit 2", RowAction::Edit)]
#[case::trash("Delete 2", RowAction::Delete)]
fn a_press_acts_on_the_record_pressed_at_its_new_place(#[case] name: &str, #[case] action: RowAction) {
    let outcomes = press_and_change(name, vec![2, 3, 0, 1]);

    let action = Some((0, action));
    assert_eq!(
        outcomes,
        [Outcome {
            action,
            ..Outcome::default()
        }]
    );
}

#[rstest]
fn a_press_on_a_record_that_is_gone_or_no_longer_drawn_does_nothing(
    #[values("Name 2, 02", "Edit 2", "Delete 2")] name: &str,
    #[values(false, true)] moved_out_of_view: bool,
) {
    let mut records: Vec<usize> = (0..100).filter(|record| *record != 2).collect();
    if moved_out_of_view {
        records.push(2);
    }

    assert_eq!(press_and_change(name, records), []);
}

#[test]
fn the_focus_follows_its_record_to_its_new_place() {
    let mut harness = hundred();
    harness.get_by_role_and_label(Role::Button, "Name 2, 02").focus();
    harness.run();

    harness.state_mut().records = Some(vec![2, 3, 0, 1]);
    harness.run();

    assert_eq!(focused(&harness).0, "Name 2, 02");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(harness.state().outcomes, [opened(0)]);
}
