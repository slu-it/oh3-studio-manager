//! The name field every sheet starts with, and the hint line under it: the Enter and focus rules the sheets share.

use egui::{Id, RichText, TextEdit, Ui, WidgetText, vec2};

use super::enter::{enter_pressed, enter_saves};
use oh3_ui::style::MIN_TOUCH;

/// Draws the label `label` and a full-width text field for `text` (at most `char_limit` characters if given) with the
/// id `field_id`. `focus_pending` is set while the sheet has not yet asked for the keyboard focus: the first call
/// takes the focus into the field and clears it.
///
/// Returns whether Enter saves in this frame (`enter_saves`, with this field the only Enter field). The caller still
/// checks that the name is valid.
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
        // The theme's style puts the text at the top of a field taller than its row.
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(12, 8));
    if let Some(limit) = char_limit {
        edit = edit.char_limit(limit);
    }
    let field = ui.add(edit).labelled_by(label.id);
    let opening = std::mem::take(focus_pending);
    if opening {
        field.request_focus();
    }
    let enter = ui.input(enter_pressed);
    enter_saves(focused, &[field_id], opening, enter)
}

/// The hint line under the name field: `hint` while there is one. The line's height stays reserved without one (as
/// tall as `reserve` would be), so the sheet does not change height and the buttons do not jump when it goes away.
pub(super) fn hint_line(ui: &mut Ui, hint: Option<&str>, reserve: &str) {
    reserved_line(ui, hint, &[reserve]);
}

/// A weak small line showing `text` while there is one. Its height is at least that of the tallest of `reserves`
/// (weak small texts laid out at the available width, wrapping as they would when shown), also while there is no text,
/// so what follows never moves whichever of them is shown.
pub(super) fn reserved_line(ui: &mut Ui, text: Option<&str>, reserves: &[&str]) {
    let width = ui.available_width();
    let height = reserves
        .iter()
        .map(|reserve| {
            WidgetText::from(RichText::new(*reserve).small().weak())
                .into_galley(ui, None, width, egui::TextStyle::Body)
                .size()
                .y
        })
        .fold(0.0, f32::max);
    match text {
        Some(text) => {
            ui.allocate_ui(vec2(width, height), |ui| {
                ui.set_min_height(height);
                ui.label(RichText::new(text).small().weak());
            });
        }
        None => {
            ui.allocate_space(vec2(0.0, height));
        }
    }
}
