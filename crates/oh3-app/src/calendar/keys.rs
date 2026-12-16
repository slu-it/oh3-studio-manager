//! The calendar's keyboard shortcuts.

use egui::{Key, Modifiers};
use oh3_core::CalendarMode;

use super::toolbar::ToolbarAction;

/// The plain keys: no modifier held.
const PLAIN: [(Key, ToolbarAction); 6] = [
    (Key::ArrowLeft, ToolbarAction::Previous),
    (Key::ArrowRight, ToolbarAction::Next),
    (Key::T, ToolbarAction::Today),
    (Key::D, ToolbarAction::Mode(CalendarMode::Day)),
    (Key::W, ToolbarAction::Mode(CalendarMode::Week)),
    (Key::M, ToolbarAction::Mode(CalendarMode::Month)),
];

/// The keys that zoom with Cmd (Ctrl) held. A US keyboard types plus as shift and equals, a German one has a plus key.
const ZOOM: [(Key, ToolbarAction); 3] = [
    (Key::Plus, ToolbarAction::ZoomIn),
    (Key::Equals, ToolbarAction::ZoomIn),
    (Key::Minus, ToolbarAction::ZoomOut),
];

/// The shortcut pressed in this frame, if any, consumed so that egui does not act on it too: left and right for
/// previous and next, T for today, D, W and M for the mode (all without Shift, Alt or Cmd/Ctrl held), Cmd/Ctrl with plus
/// or equals and with minus to zoom, and Cmd/Ctrl+N for a new entry (consumed, but not reported, when `can_add` is not
/// set). Only the zoom and the new entry unless the calendar `navigates`: on a booking's page the day and the mode are fixed.
/// While `focused` (a widget has the keyboard focus) the arrows are left to egui, which moves the focus with
/// them.
pub(super) fn pressed(
    input: &mut egui::InputState,
    can_add: bool,
    focused: bool,
    navigates: bool,
) -> Option<ToolbarAction> {
    if input.consume_key(Modifiers::COMMAND, Key::N) {
        return can_add.then_some(ToolbarAction::NewEntry);
    }
    let zoom = ZOOM
        .into_iter()
        .find(|&(key, _)| input.consume_key(Modifiers::COMMAND, key));
    if let Some((_, action)) = zoom {
        return Some(action);
    }
    if !navigates || !input.modifiers.is_none() {
        return None;
    }
    PLAIN
        .into_iter()
        .filter(|(key, _)| !focused || !matches!(key, Key::ArrowLeft | Key::ArrowRight))
        .find_map(|(key, action)| input.consume_key(Modifiers::NONE, key).then_some(action))
}
