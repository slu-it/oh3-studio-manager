//! Which presses of Enter and Escape count for a sheet, and when Enter saves it: the rules every sheet shares.

use egui::{Event, Id, InputState, Key};

/// Whether Enter went down in this frame: a first press, not the repeat of a held key (holding Enter on the button that
/// opens a sheet must not save the sheet).
pub(super) fn enter_pressed(input: &InputState) -> bool {
    first_press(input, Key::Enter)
}

/// Whether `key` went down in this frame: a first press, not the repeat of a held key.
pub(super) fn first_press(input: &InputState, key: Key) -> bool {
    presses(input, key).any(|repeat| !repeat)
}

/// Whether this frame has a repeat of the held `key`.
pub(super) fn repeated(input: &InputState, key: Key) -> bool {
    presses(input, key).any(|repeat| repeat)
}

/// The presses of `key` in this frame: whether each is the repeat of a held key.
fn presses(input: &InputState, key: Key) -> impl Iterator<Item = bool> {
    input.events.iter().filter_map(move |event| match event {
        Event::Key {
            key: pressed,
            pressed: true,
            repeat,
            ..
        } if *pressed == key => Some(*repeat),
        _ => None,
    })
}

/// Takes the presses of Enter out of `input`, so that no widget gets them: all of them, or only the repeats of a held key.
pub(super) fn drop_enter(input: &mut InputState, only_repeats: bool) {
    input.events.retain(|event| {
        !matches!(
            event,
            Event::Key {
                key: Key::Enter,
                pressed: true,
                repeat,
                ..
            } if *repeat || !only_repeats
        )
    });
}

/// Whether Enter saves in this frame. `focused_at_start` is the widget that had the keyboard focus before the sheet's
/// first widget ran (Enter in a text field ends its focus within the frame, so it must be read first), `enter_fields`
/// the single-line text fields where Enter saves, `opening` whether this is the frame the sheet opened in (it still
/// holds the Enter that pressed the button opening it) and `enter` whether Enter was pressed.
///
/// Enter saves when the focus is in one of `enter_fields`, or nowhere (e.g. after a click on the backdrop). On any
/// other widget (a swatch, a checkbox, a dropdown, the date button, the note, Cancel or Save) it only acts on that
/// widget. The caller still checks that the sheet is valid.
pub(super) fn enter_saves(focused_at_start: Option<Id>, enter_fields: &[Id], opening: bool, enter: bool) -> bool {
    !opening && enter && focused_at_start.is_none_or(|id| enter_fields.contains(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE: fn() -> Id = || Id::unique("title");
    const NOTE: fn() -> Id = || Id::unique("note");

    #[rstest::rstest]
    #[case::in_a_field(Some(TITLE()), false, true, true)]
    #[case::in_the_other_field(Some(Id::unique("phone")), false, true, true)]
    #[case::nothing_focused(None, false, true, true)]
    #[case::opening_frame(None, true, true, false)]
    #[case::opening_frame_with_focus_in_a_field(Some(TITLE()), true, true, false)]
    #[case::in_the_note(Some(NOTE()), false, true, false)]
    #[case::on_a_button(Some(Id::unique("save")), false, true, false)]
    #[case::no_enter_in_a_field(Some(TITLE()), false, false, false)]
    #[case::no_enter_nothing_focused(None, false, false, false)]
    fn enter_saves_only_after_opening_with_the_focus_in_an_enter_field_or_nowhere(
        #[case] focused: Option<Id>,
        #[case] opening: bool,
        #[case] enter: bool,
        #[case] saves: bool,
    ) {
        let fields = [TITLE(), Id::unique("phone")];

        assert_eq!(enter_saves(focused, &fields, opening, enter), saves);
    }

    fn enter_event(pressed: bool) -> Event {
        Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The input of the frame after one with `before`.
    fn input_after(before: Vec<Event>, events: Vec<Event>) -> InputState {
        let raw = |events| egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        InputState::default()
            .begin_pass(raw(before), false, 1.0, egui::InputOptions::default())
            .begin_pass(raw(events), false, 1.0, egui::InputOptions::default())
    }

    #[rstest::rstest]
    #[case::first_press(vec![], vec![enter_event(true)], true)]
    #[case::repeat_of_a_held_key(vec![enter_event(true)], vec![enter_event(true)], false)]
    #[case::press_again_after_release(vec![enter_event(true), enter_event(false)], vec![enter_event(true)], true)]
    #[case::release(vec![enter_event(true)], vec![enter_event(false)], false)]
    #[case::nothing(vec![], vec![], false)]
    fn only_a_first_press_of_enter_counts(
        #[case] before: Vec<Event>,
        #[case] events: Vec<Event>,
        #[case] pressed: bool,
    ) {
        assert_eq!(enter_pressed(&input_after(before, events)), pressed);
    }

    #[test]
    fn without_enter_fields_only_an_unfocused_sheet_saves() {
        assert!(enter_saves(None, &[], false, true));
        assert!(!enter_saves(Some(TITLE()), &[], false, true));
    }
}
