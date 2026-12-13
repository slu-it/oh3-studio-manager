//! The button row at the end of the sheet and the dialog: Cancel, then the action, right-aligned.

use egui::{Align, Button, Layout, Response, RichText, Ui, vec2};

use crate::style::MIN_TOUCH;

/// Least width of each of the two buttons, in points.
const BUTTON_WIDTH: f32 = 128.0;

/// How a button in the row looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// The theme's plain button.
    Plain,
    /// Strong text on the selection fill: the emphasised answer.
    Emphasised,
    /// Text in the destructive colour.
    Destructive,
}

/// One button of the row.
#[derive(Debug, Clone)]
pub(super) struct Choice {
    pub(super) label: String,
    pub(super) look: Look,
    pub(super) enabled: bool,
}

impl Choice {
    pub(super) fn new(label: impl Into<String>, look: Look) -> Self {
        Self {
            label: label.into(),
            look,
            enabled: true,
        }
    }

    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Draws `cancel` and `action` right-aligned in one row; Cancel comes first in the Tab order, so Tab then Enter never
/// takes the action. Returns their responses (cancel, action).
pub(super) fn button_row(ui: &mut Ui, cancel: &Choice, action: &Choice) -> (Response, Response) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(ui.available_width() - 2.0 * BUTTON_WIDTH - ui.spacing().item_spacing.x);
        (add(ui, cancel), add(ui, action))
    })
    .inner
}

fn add(ui: &mut Ui, choice: &Choice) -> Response {
    let text = RichText::new(choice.label.as_str());
    let button = match choice.look {
        Look::Plain => Button::new(text),
        Look::Emphasised => Button::new(text.strong()).fill(ui.visuals().selection.bg_fill),
        Look::Destructive => Button::new(text.color(crate::style::destructive(ui.visuals()))),
    };
    ui.add_enabled(choice.enabled, button.min_size(vec2(BUTTON_WIDTH, MIN_TOUCH)))
}
