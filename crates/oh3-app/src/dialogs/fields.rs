//! The controls the sheets with text fields share: a labelled single-line field, the note, the inline error under a
//! field and the warning box.

use egui::accesskit::Role;
use egui::{Button, Frame, Id, Response, RichText, TextEdit, Ui, WidgetInfo, vec2};
use egui_phosphor::regular::WARNING;
use jiff::civil::Date;
use oh3_core::FieldError;
use rust_i18n::t;

use super::info_icon;
use super::sheet_frame::WarningLine;
use crate::calendar::format;
use crate::style::{MIN_TOUCH, destructive, keep_focus_in_view};
use crate::widgets::month_picker;

/// Rows the note shows before it scrolls.
pub(super) const NOTE_MAX_ROWS: f32 = 8.0;
/// Rows the note shows when empty.
const NOTE_MIN_ROWS: usize = 4;
/// Space inside the warning box's edge.
const WARNING_MARGIN: i8 = 10;

/// The warning lines shown before the rest is counted.
pub(super) const WARNING_LINES: usize = 3;

/// What a text line shows besides its label and field.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LineExtras<'a> {
    /// The placeholder of the empty field: what the value falls back to; none when it does not.
    pub(super) hint: Option<&'a str>,
    /// An info icon right of the label: its id, its accessible name and its text.
    pub(super) info: Option<(Id, &'a str, &'a str)>,
}

/// A label above a single-line text field `text` with the id `id`, as wide as the row. Returns the field's response;
/// `focus` takes the keyboard focus into it, `reveal` scrolls it into view.
pub(super) fn text_line(ui: &mut Ui, id: Id, label: &str, text: &mut String, focus: (bool, bool)) -> Response {
    text_line_with(ui, id, label, text, focus, LineExtras::default())
}

/// [`text_line`] with the placeholder and the info icon of `extras`.
pub(super) fn text_line_with(
    ui: &mut Ui,
    id: Id,
    label: &str,
    text: &mut String,
    (focus, reveal): (bool, bool),
    extras: LineExtras<'_>,
) -> Response {
    let label = ui.label(label);
    if let Some((info, name, info_text)) = extras.info {
        info_icon::show(ui, info, label.rect, (name, info_text));
    }
    let mut edit = TextEdit::singleline(text)
        .id(id)
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, MIN_TOUCH))
        // The theme's style puts the text at the top of a field taller than its row.
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(12, 8));
    if let Some(hint) = extras.hint {
        edit = edit.hint_text(hint.to_owned());
    }
    let field = ui.add(edit).labelled_by(label.id);
    if focus {
        field.request_focus();
    }
    if reveal {
        // The short window shows the fields from their top: bring the focused one into view. Every sheet's focused field
        // is its first one now (2026-12-18), so this moves nothing; kept for a sheet that opens on a field further down.
        field.scroll_to_me(None);
    }
    // egui scrolls to the cursor when the text or the cursor changes, not when Tab brings the focus.
    keep_focus_in_view(&field);
    field
}

/// The date: a label above a button as wide as the row that shows the day written out and opens the month picker. Returns
/// the day picked this frame. The button's accessible name has the field and the day; it takes the focus in view. A
/// `fixed` day cannot be changed: the button is disabled.
pub(super) fn date_field(ui: &mut Ui, day: Date, today: Date, fixed: bool) -> Option<Date> {
    ui.label(t!("entry.date"));
    let text = format::day_label(day);
    let button = Button::new(&text).min_size(vec2(ui.available_width(), MIN_TOUCH));
    let button = ui.add_enabled(!fixed, button);
    // The visible text is the date; a screen reader also hears which field it is.
    button.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            button.enabled(),
            t!("entry.date_button", day = text.as_str()),
        )
    });
    keep_focus_in_view(&button);
    month_picker::popup(ui, &button, day, today)
}

/// The note under `label`: four rows, growing to eight, then scrolling in an area with the id `scroll`. Returns the
/// field's response.
pub(super) fn note_field(ui: &mut Ui, id: Id, scroll: Id, label: &str, text: &mut String) -> Response {
    let label = ui.label(label);
    let row = ui.text_style_height(&egui::TextStyle::Body);
    let area = egui::ScrollArea::vertical()
        .id_salt(scroll)
        .max_height(row * NOTE_MAX_ROWS + 16.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(text)
                    .id(id)
                    .desired_rows(NOTE_MIN_ROWS)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(12, 8)),
            )
            .labelled_by(label.id)
        });
    let field = area.inner;
    if field.gained_focus() {
        // The part of the note its area shows: the field's own rect is the whole text.
        ui.scroll_to_rect(area.inner_rect, None);
    }
    field
}

/// The inline error under a field: small, in the destructive colour. Nothing when `error` is `None`.
pub(super) fn error_line(ui: &mut Ui, error: Option<String>) {
    if let Some(text) = error {
        ui.label(RichText::new(text).small().color(destructive(ui.visuals())));
    }
}

/// The warning box: a warning icon and `title`, then the first `shown` lines, one row each, and the count of the rest: on
/// a row of its own, or, with `count_on_title`, right-aligned on the title's row (it saves a row).
pub(super) fn warning_box(ui: &mut Ui, title: &str, lines: &[WarningLine], (shown, count_on_title): (usize, bool)) {
    let accent = ui.visuals().selection.bg_fill;
    let more = lines.len().checked_sub(shown).filter(|more| *more > 0);
    Frame::new()
        .fill(accent.gamma_multiply(0.35))
        .stroke(egui::Stroke::new(1.0, accent))
        .corner_radius(8)
        .inner_margin(WARNING_MARGIN)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Closer lines keep the box small in a short window.
            ui.spacing_mut().item_spacing.y = 2.0;
            // And a title row of the label's height, not of a touch target's.
            let row = ui.text_style_height(&egui::TextStyle::Body);
            ui.spacing_mut().interact_size.y = row;
            let head = |ui: &mut Ui| {
                ui.label(RichText::new(WARNING).color(ui.visuals().selection.stroke.color));
                ui.label(RichText::new(title).strong());
            };
            if let Some(more) = more.filter(|_| count_on_title) {
                egui::Sides::new().show(ui, head, |ui| {
                    ui.label(t!("calendar.more", count = more));
                });
            } else {
                ui.horizontal(head);
            }
            for line in lines.iter().take(shown) {
                let label = ui.add(egui::Label::new(&line.shown).truncate());
                label.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &line.spoken));
            }
            if let Some(more) = more.filter(|_| !count_on_title) {
                ui.label(t!("calendar.more", count = more));
            }
        });
}

/// The error text of a details field.
pub(super) fn field_error(error: FieldError) -> String {
    match error {
        FieldError::TooLong { max } => t!("entry.error_too_long", max = max),
        FieldError::InvalidPhone => t!("customer.error_phone"),
        FieldError::InvalidEmail => t!("customer.error_email"),
        FieldError::InvalidPeople => t!("booking.error_people"),
    }
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::name_field::name_field;
    use crate::test_support::below_the_middle;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Draws a single-line field with the keyboard focus over the text.
    type Field = fn(&mut Ui, &mut String);

    #[rstest::rstest]
    #[case::text_line(|ui: &mut Ui, text: &mut String| {
        text_line(ui, Id::unique("field"), "Name", text, (true, false));
    })]
    #[case::name_field(|ui: &mut Ui, text: &mut String| {
        name_field(ui, Id::unique("field"), "Name", text, None, &mut true);
    })]
    fn the_text_and_the_cursor_are_in_the_middle_of_a_single_line_field(#[case] field: Field) {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(400.0, 200.0))
            .with_context_setup(crate::style::apply)
            .build_ui_state(move |ui, text: &mut String| field(ui, text), "Anna".to_owned());
        harness.run();

        let field = harness.get_by_role(Role::TextInput).rect();
        assert_eq!(field.height(), MIN_TOUCH, "setup");
        let (text, cursor) = below_the_middle(&harness, field, "Anna");
        assert!(
            text.abs() <= 0.5 && cursor.abs() <= 0.5,
            "text {text}, cursor {cursor} below the middle"
        );
    }
}
