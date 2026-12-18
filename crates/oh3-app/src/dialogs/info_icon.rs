//! The info icon by a field's label: the text on hover, and as a popup under the icon on a click, a tap, or Space or Enter
//! while the icon has the keyboard focus (`docs/ui-conventions.md`).

use egui::accesskit::Role;
use egui::{
    Id, Popup, PopupCloseBehavior, Rect, Response, RichText, Sense, TextStyle, Ui, WidgetInfo, WidgetText, vec2,
};
use egui_phosphor::regular::INFO;

use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// The widest the popup's text gets before it wraps.
const POPUP_WIDTH: f32 = 280.0;

/// The icon with `text` as its information and `name` as its accessible name, drawn right of `label`, the label just
/// drawn in `ui`. The icon is not part of the layout: it takes no room, so the label's row stays as tall as it is. Its
/// hit area is as tall as the label's row and at least [`MIN_TOUCH`] wide, centred on the glyph. `id` is the icon's own.
pub(super) fn show(ui: &mut Ui, id: Id, label: Rect, (name, text): (&str, &str)) -> Response {
    let glyph = WidgetText::from(RichText::new(INFO).color(ui.visuals().weak_text_color())).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    let left = label.right() + ui.spacing().item_spacing.x / 2.0;
    let glyph_rect = Rect::from_min_size(egui::pos2(left, label.center().y - glyph.size().y / 2.0), glyph.size());
    let width = glyph.size().x.max(MIN_TOUCH);
    let area = Rect::from_center_size(glyph_rect.center(), vec2(width, label.height()));
    let response = ui.interact(area, id, Sense::click());
    ui.painter()
        .galley(glyph_rect.min, glyph, ui.visuals().weak_text_color());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    // What a screen reader says besides the name: the popup is not there until it is opened.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(text.to_owned()));
    keep_focus_in_view(&response);
    let response = response.on_hover_text(text);
    // A popup that stays open when Tab moves the focus on would make the sheet's Enter quiet (`popup_open`). One opened by a
    // click never had the focus, so only a lost focus closes it.
    if response.lost_focus() {
        Popup::close_id(ui.ctx(), Popup::default_response_id(&response));
    }
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_max_width(POPUP_WIDTH);
            ui.label(text);
        });
    response
}
