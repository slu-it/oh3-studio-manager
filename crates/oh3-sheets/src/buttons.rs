//! The button row at the end of the sheet and the dialog: Cancel, then the action, right-aligned.

use egui::{Align, Button, Layout, Response, RichText, Ui, WidgetText, vec2};

use oh3_ui::style::MIN_TOUCH;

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
    let (_, cancel, action) = button_row_with(ui, None, cancel, action);
    (cancel, action)
}

/// One button `choice` right-aligned in a row, for a dialog that offers a single answer.
pub(super) fn button_alone(ui: &mut Ui, choice: &Choice) -> Response {
    let width = width(ui, choice);
    let row = vec2(ui.available_width(), MIN_TOUCH);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| add(ui, choice, width))
        .inner
}

/// [`button_row`] with a button `leading` at the row's left edge (first in the Tab order): returns its response too.
pub(super) fn button_row_with(
    ui: &mut Ui,
    leading: Option<&Choice>,
    cancel: &Choice,
    action: &Choice,
) -> (Option<Response>, Response, Response) {
    // Left to right keeps the focus order; the leading space that pushes the pair right needs the widths first.
    let (cancel_width, action_width) = (width(ui, cancel), width(ui, action));
    let leading_width = leading.map(|choice| width(ui, choice));
    // One touch target tall: a row that took the rest of the height would centre its buttons in it.
    let row = vec2(ui.available_width(), MIN_TOUCH);
    ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
        let spacing = ui.spacing().item_spacing.x;
        let leading = leading.zip(leading_width).map(|(choice, width)| add(ui, choice, width));
        let spare = ui.available_width() - cancel_width - action_width - spacing;
        ui.add_space(spare.max(0.0));
        (leading, add(ui, cancel, cancel_width), add(ui, action, action_width))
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
        Look::Destructive => text.color(oh3_ui::style::destructive(ui.visuals())),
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
