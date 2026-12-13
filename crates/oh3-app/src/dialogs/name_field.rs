//! The name field every sheet starts with, and the hint line under it: the Enter and focus rules the sheets share.

use egui::{Id, Key, RichText, TextEdit, Ui, WidgetText, vec2};

use crate::style::MIN_TOUCH;

/// Draws the label `label` and a full-width text field for `text` (at most `char_limit` characters if given) with the
/// id `field_id`. `focus_pending` is set while the sheet has not yet asked for the keyboard focus: the first call
/// takes the focus into the field and clears it.
///
/// Returns whether Enter saves in this frame: only when the frame is not the one the sheet opened in (it still holds
/// the Enter that pressed the button opening it) and the field or nothing (e.g. after a click on the backdrop) had the
/// focus at the start of the frame. Enter on another focused widget (a swatch, a checkbox) only acts on that widget;
/// on Cancel or Save it presses that button. The caller still checks that the name is valid.
pub(super) fn name_field(
    ui: &mut Ui,
    field_id: Id,
    label: &str,
    text: &mut String,
    char_limit: Option<usize>,
    focus_pending: &mut bool,
) -> bool {
    // Read before any widget runs: Enter in the field ends its focus within this frame.
    let focused = ui.memory(egui::Memory::focused);
    let label = ui.label(label);
    let mut edit = TextEdit::singleline(text)
        .id(field_id)
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, MIN_TOUCH))
        .margin(egui::Margin::symmetric(12, 8));
    if let Some(limit) = char_limit {
        edit = edit.char_limit(limit);
    }
    let field = ui.add(edit).labelled_by(label.id);
    let opening = std::mem::take(focus_pending);
    if opening {
        field.request_focus();
    }
    !opening && focused.is_none_or(|id| id == field_id) && ui.input(|input| input.key_pressed(Key::Enter))
}

/// The hint line under the name field: `hint` while there is one. The line's height stays reserved without one (as
/// tall as `reserve` would be), so the sheet does not change height and the buttons do not jump when it goes away.
pub(super) fn hint_line(ui: &mut Ui, hint: Option<&str>, reserve: &str) {
    if let Some(text) = hint {
        ui.label(RichText::new(text).small().weak());
        return;
    }
    let galley = WidgetText::from(RichText::new(reserve).small().weak()).into_galley(
        ui,
        None,
        ui.available_width(),
        egui::TextStyle::Body,
    );
    ui.allocate_space(vec2(0.0, galley.size().y));
}
