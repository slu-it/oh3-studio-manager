//! The booking sheet's controls: labelled text fields, the dropdowns, the inline errors and the overlap warning.

use egui::{Align, Atom, Button, ComboBox, Frame, Id, Response, RichText, TextEdit, Ui, vec2};
use egui_phosphor::regular::WARNING;
use oh3_core::{BookingType, BookingTypeId, FieldError, Quarter, Studio, StudioError, StudioId, TimeError};
use rust_i18n::t;

use crate::studio_colors;
use crate::style::{MIN_TOUCH, destructive, keep_focus_in_view};

/// Height of a time dropdown's open list.
const TIME_LIST_HEIGHT: f32 = 264.0;
/// Diameter of a studio's colour dot in the dropdown.
const DOT: f32 = 12.0;
/// Rows the note shows before it scrolls.
pub(super) const NOTE_MAX_ROWS: f32 = 8.0;

/// A label above a single-line text field `text` with the id `id`, `width` wide (the row's, if `None`). Returns the
/// field's response; `focus` takes the keyboard focus into it, `reveal` scrolls it into view.
pub(super) fn text_line(
    ui: &mut Ui,
    id: Id,
    label: &str,
    text: &mut String,
    width: Option<f32>,
    (focus, reveal): (bool, bool),
) -> Response {
    let label = ui.label(label);
    let edit = TextEdit::singleline(text)
        .id(id)
        .desired_width(width.unwrap_or(f32::INFINITY))
        .min_size(vec2(0.0, MIN_TOUCH))
        .margin(egui::Margin::symmetric(12, 8));
    let field = ui.add(edit).labelled_by(label.id);
    if focus {
        field.request_focus();
    }
    if reveal {
        // The short window shows the fields from their top: bring the focused one into view.
        field.scroll_to_me(None);
    }
    // egui scrolls to the cursor when the text or the cursor changes, not when Tab brings the focus.
    keep_focus_in_view(&field);
    field
}

/// The inline error under a field: small, in the destructive colour. Nothing when `error` is `None`.
pub(super) fn error_line(ui: &mut Ui, error: Option<String>) {
    if let Some(text) = error {
        ui.label(RichText::new(text).small().color(destructive(ui.visuals())));
    }
}

/// The studio dropdown, labelled by `label`: each entry with its colour dot. Returns the studio picked this frame.
pub(super) fn studio_dropdown(
    ui: &mut Ui,
    id: Id,
    label: Id,
    selected: Option<StudioId>,
    studios: &[Studio],
) -> Option<StudioId> {
    let dark = ui.visuals().dark_mode;
    let entry = |studio: &Studio| {
        let fill = studio_colors::fill(studio.color, dark);
        (
            Atom::paint(vec2(DOT, DOT), move |ui, args| {
                studio_colors::dot(ui.painter(), args.rect.center(), DOT, fill);
            }),
            studio.name.as_str().to_owned(),
        )
    };
    let current = studios.iter().find(|studio| Some(studio.id) == selected);
    let mut picked = None;
    let combo = ComboBox::from_id_salt(id).width(ui.available_width());
    let combo = match current {
        Some(studio) => combo.selected_text(entry(studio)),
        None => combo.selected_text(t!("booking.studio_none").into_owned()),
    };
    let response = combo
        .show_ui(ui, |ui| {
            for studio in studios {
                let chosen = Some(studio.id) == selected;
                if ui.add(Button::selectable(chosen, entry(studio))).clicked() {
                    picked = Some(studio.id);
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    response.labelled_by(label);
    picked
}

/// The booking type dropdown, labelled by `label`: "no type" and the types in order. Sets `selected` to the choice
/// made.
pub(super) fn kind_dropdown(
    ui: &mut Ui,
    id: Id,
    label: Id,
    selected: &mut Option<BookingTypeId>,
    types: &[BookingType],
) {
    let none = t!("booking.kind_none").into_owned();
    let current = types
        .iter()
        .find(|kind| Some(kind.id) == *selected)
        .map_or_else(|| none.clone(), |kind| kind.name.as_str().to_owned());
    let mut chosen = *selected;
    let response = ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .selected_text(current)
        .show_ui(ui, |ui| {
            if ui.selectable_label(selected.is_none(), &none).clicked() {
                chosen = None;
            }
            for kind in types {
                if ui
                    .selectable_label(Some(kind.id) == *selected, kind.name.as_str())
                    .clicked()
                {
                    chosen = Some(kind.id);
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    response.labelled_by(label);
    *selected = chosen;
}

/// A dropdown of `quarters` with `selected` marked, `width` wide, labelled by `label`. The open list is scrolled so
/// `selected` is in view when it opens (and not again while it stays open, so the user can scroll). Returns the
/// quarter picked this frame.
pub(super) fn time_dropdown(
    ui: &mut Ui,
    id: Id,
    label: Id,
    selected: Quarter,
    quarters: impl Iterator<Item = Quarter>,
) -> Option<Quarter> {
    let scrolled = id.with("scrolled");
    let mut picked = None;
    let response = ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .height(TIME_LIST_HEIGHT)
        .selected_text(selected.to_string())
        .show_ui(ui, |ui| {
            for quarter in quarters {
                let entry = ui.selectable_label(quarter == selected, quarter.to_string());
                if quarter == selected && !ui.data(|data| data.get_temp::<bool>(scrolled).unwrap_or(false)) {
                    entry.scroll_to_me_animation(Some(Align::Center), egui::style::ScrollAnimation::none());
                    ui.data_mut(|data| data.insert_temp(scrolled, true));
                }
                if entry.clicked() {
                    picked = Some(quarter);
                }
            }
        });
    if response.inner.is_none() {
        ui.data_mut(|data| data.insert_temp(scrolled, false));
    }
    keep_focus_in_view(&response.response);
    response.response.labelled_by(label);
    picked
}

/// Space inside the warning box's edge.
const WARNING_MARGIN: i8 = 10;

/// The warning lines shown before the rest is counted.
pub(super) const WARNING_LINES: usize = 3;

/// The warning box: a warning icon and "Overlaps with:", then the first lines, one row each, and the count of the rest.
pub(super) fn overlap_box(ui: &mut Ui, lines: &[String]) {
    let accent = ui.visuals().selection.bg_fill;
    Frame::new()
        .fill(accent.gamma_multiply(0.35))
        .stroke(egui::Stroke::new(1.0, accent))
        .corner_radius(8)
        .inner_margin(WARNING_MARGIN)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Closer lines keep the box small in a short window.
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(WARNING).color(ui.visuals().selection.stroke.color));
                ui.label(RichText::new(t!("booking.overlap")).strong());
            });
            for line in lines.iter().take(WARNING_LINES) {
                ui.add(egui::Label::new(line).truncate());
            }
            if let Some(more) = lines.len().checked_sub(WARNING_LINES).filter(|more| *more > 0) {
                ui.label(t!("calendar.more", count = more));
            }
        });
}

/// The line shown while a save has waited long: "Saving …".
pub(super) fn saving_line(ui: &mut Ui) {
    ui.label(RichText::new(t!("booking.saving")).weak());
}

/// The failure of a save, above the buttons: the warning icon and the message in the destructive colour, below it the
/// technical text in small type on one row, cut with "…".
pub(super) fn save_failure(ui: &mut Ui, detail: &str) {
    let color = destructive(ui.visuals());
    ui.horizontal(|ui| {
        ui.label(RichText::new(WARNING).color(color));
        ui.label(RichText::new(t!("booking.save_failed")).color(color));
    });
    ui.add(egui::Label::new(RichText::new(detail).small().color(color)).truncate());
}

/// The error text of a details field.
pub(super) fn field_error(error: FieldError) -> String {
    match error {
        FieldError::TooLong { max } => t!("booking.error_too_long", max = max),
        FieldError::InvalidPhone => t!("booking.error_phone"),
        FieldError::InvalidEmail => t!("booking.error_email"),
        FieldError::InvalidPeople => t!("booking.error_people"),
    }
    .into_owned()
}

/// The error text of the times.
pub(super) fn time_error(error: TimeError) -> String {
    match error {
        TimeError::EndNotAfterStart => t!("booking.error_end"),
        TimeError::StartAtMidnightEnd => t!("booking.error_start_midnight"),
    }
    .into_owned()
}

/// The error text of the studio.
pub(super) fn studio_error(error: StudioError) -> String {
    match error {
        StudioError::NoStudio => t!("booking.error_no_studio"),
    }
    .into_owned()
}
