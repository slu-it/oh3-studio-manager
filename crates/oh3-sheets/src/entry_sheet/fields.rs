//! The entry sheet's own controls: the dropdowns and the texts of the studio and time errors.

use egui::{Align, Atom, Button, ComboBox, Id, Ui, vec2};
use oh3_core::{EntryType, EntryTypeId, Quarter, Studio, StudioError, StudioId, TimeError};
use rust_i18n::t;

use oh3_ui::studio_colors;
use oh3_ui::style::keep_focus_in_view;

/// Height of a time dropdown's open list.
const TIME_LIST_HEIGHT: f32 = 264.0;
/// Diameter of a studio's colour dot in the dropdown.
const DOT: f32 = 12.0;

/// The studio dropdown, labelled by `label`: each item with its colour dot. Returns the studio picked this frame.
pub(super) fn studio_dropdown(
    ui: &mut Ui,
    id: Id,
    label: Id,
    selected: Option<StudioId>,
    studios: &[Studio],
) -> Option<StudioId> {
    let dark = ui.visuals().dark_mode;
    let item = |studio: &Studio| {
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
    let combo = ComboBox::from_id_salt(id).width(ui.available_width()).truncate();
    let combo = match current {
        Some(studio) => combo.selected_text(item(studio)),
        None => combo.selected_text(t!("entry.studio_none").into_owned()),
    };
    let response = combo
        .show_ui(ui, |ui| {
            for studio in studios {
                let chosen = Some(studio.id) == selected;
                if ui.add(Button::selectable(chosen, item(studio))).clicked() {
                    picked = Some(studio.id);
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    response.labelled_by(label);
    picked
}

/// The entry type dropdown, labelled by `label`: "no type" and the types in order. Sets `selected` to the choice
/// made.
pub(super) fn kind_dropdown(ui: &mut Ui, id: Id, label: Id, selected: &mut Option<EntryTypeId>, types: &[EntryType]) {
    let none = t!("entry.kind_none").into_owned();
    let current = types
        .iter()
        .find(|kind| Some(kind.id) == *selected)
        .map_or_else(|| none.clone(), |kind| kind.name.as_str().to_owned());
    let mut chosen = *selected;
    let response = ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .truncate()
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
                let item = ui.selectable_label(quarter == selected, quarter.to_string());
                if quarter == selected && !ui.data(|data| data.get_temp::<bool>(scrolled).unwrap_or(false)) {
                    item.scroll_to_me_animation(Some(Align::Center), egui::style::ScrollAnimation::none());
                    ui.data_mut(|data| data.insert_temp(scrolled, true));
                }
                if item.clicked() {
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

/// The error text of the times.
pub(super) fn time_error(error: TimeError) -> String {
    match error {
        TimeError::EndNotAfterStart => t!("entry.error_end"),
        TimeError::StartAtMidnightEnd => t!("entry.error_start_midnight"),
    }
    .into_owned()
}

/// The error text of the studio.
pub(super) fn studio_error(error: StudioError) -> String {
    match error {
        StudioError::NoStudio => t!("entry.error_no_studio"),
    }
    .into_owned()
}
