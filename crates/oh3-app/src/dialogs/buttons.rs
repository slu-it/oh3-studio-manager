//! The button row at the end of the sheet and the dialog: Cancel, then the action, right-aligned.

use egui::{Align, Button, Layout, Response, RichText, Ui, WidgetText, vec2};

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
/// takes the action. Each button is at least [`BUTTON_WIDTH`] wide and as wide as its label needs. Returns their
/// responses (cancel, action). If the pair is wider than the row it starts at the row's left edge and overflows to the
/// right.
pub(super) fn button_row(ui: &mut Ui, cancel: &Choice, action: &Choice) -> (Response, Response) {
    // Left to right keeps the focus order; the leading space that pushes the pair right needs the widths first.
    let (cancel_width, action_width) = (width(ui, cancel), width(ui, action));
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let spare = ui.available_width() - cancel_width - action_width - ui.spacing().item_spacing.x;
        ui.add_space(spare.max(0.0));
        (add(ui, cancel, cancel_width), add(ui, action, action_width))
    })
    .inner
}

/// The width of the button for `choice`: its label and the button padding, but at least [`BUTTON_WIDTH`].
fn width(ui: &Ui, choice: &Choice) -> f32 {
    let galley = text(ui, choice).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    (galley.size().x + 2.0 * ui.spacing().button_padding.x).max(BUTTON_WIDTH)
}

/// The label as the button draws it.
fn text(ui: &Ui, choice: &Choice) -> WidgetText {
    let text = RichText::new(choice.label.as_str());
    match choice.look {
        Look::Plain => text,
        Look::Emphasised => text.strong(),
        Look::Destructive => text.color(crate::style::destructive(ui.visuals())),
    }
    .into()
}

fn add(ui: &mut Ui, choice: &Choice, width: f32) -> Response {
    let button = Button::new(text(ui, choice));
    let button = match choice.look {
        Look::Emphasised => button.fill(ui.visuals().selection.bg_fill),
        Look::Plain | Look::Destructive => button,
    };
    ui.add_enabled(choice.enabled, button.min_size(vec2(width, MIN_TOUCH)))
}
