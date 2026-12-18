//! Which presses of a key count: a first press, not the repeats of a held key. The sheets (Enter, Escape) and the payment
//! filter (Enter, Space) share these.

use egui::{Event, InputState, Key};

/// Whether `key` went down in this frame: a first press, not the repeat of a held key.
pub(crate) fn first_press(input: &InputState, key: Key) -> bool {
    presses(input, key).any(|repeat| !repeat)
}

/// Whether this frame has a repeat of the held `key`.
pub(crate) fn repeated(input: &InputState, key: Key) -> bool {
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

/// Takes the presses of `keys` out of `input`, so that no widget gets them: all of them, or only the repeats of a held
/// key.
pub(crate) fn drop_presses(input: &mut InputState, keys: &[Key], only_repeats: bool) {
    input.events.retain(|event| {
        !matches!(
            event,
            Event::Key {
                key,
                pressed: true,
                repeat,
                ..
            } if keys.contains(key) && (*repeat || !only_repeats)
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// The input of the frame with `events`, after one in which Enter, Space and A went down: egui marks a press of a key
    /// that is already down as a repeat.
    fn input_of(events: Vec<Event>) -> InputState {
        let raw = |events| egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let first = vec![press(Key::Enter, false), press(Key::Space, false), press(Key::A, false)];
        InputState::default()
            .begin_pass(raw(first), false, 1.0, egui::InputOptions::default())
            .begin_pass(raw(events), false, 1.0, egui::InputOptions::default())
    }

    fn press(key: Key, repeat: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn release(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The (key, pressed, repeat) of the key events left in `input`.
    fn left(input: &InputState) -> Vec<(Key, bool, bool)> {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Key {
                    key, pressed, repeat, ..
                } => Some((*key, *pressed, *repeat)),
                _ => None,
            })
            .collect()
    }

    #[rstest]
    #[case::only_repeats(true, &[(Key::Enter, false, false), (Key::Enter, true, false), (Key::A, true, true)])]
    #[case::all_presses(false, &[(Key::Enter, false, false), (Key::A, true, true)])]
    fn the_presses_of_the_named_keys_leave_the_input_and_no_others(
        #[case] only_repeats: bool,
        #[case] expected: &[(Key, bool, bool)],
    ) {
        // Enter goes up and down again, so that its next press is a first one, and goes down once more.
        let mut input = input_of(vec![
            release(Key::Enter),
            press(Key::Enter, false),
            press(Key::Enter, true),
            press(Key::Space, true),
            press(Key::A, true),
        ]);

        drop_presses(&mut input, &[Key::Enter, Key::Space], only_repeats);

        assert_eq!(left(&input), expected);
    }

    #[rstest]
    #[case::repeat(vec![press(Key::Enter, true)], false, true)]
    #[case::other_key(vec![press(Key::Space, true)], false, false)]
    #[case::release(vec![release(Key::Enter)], false, false)]
    fn a_first_press_and_a_repeat_are_told_apart(
        #[case] events: Vec<Event>,
        #[case] first: bool,
        #[case] repeat: bool,
    ) {
        let input = input_of(events);

        assert_eq!(first_press(&input, Key::Enter), first);
        assert_eq!(repeated(&input, Key::Enter), repeat);
    }
}
