//! The customer's data under the title: email and phone, each with a button that copies it, and the notes.

use egui::accesskit::Role;
use egui::{Align, Button, Id, Label, Layout, Sense, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, vec2};
use egui_phosphor::regular::COPY;
use oh3_core::Customer;
use rust_i18n::t;

use oh3_ui::contact::{self, Kind};
use oh3_ui::style::{MIN_TOUCH, button_width, keep_focus_in_view};

/// How many lines of the notes show; the others scroll.
const NOTE_LINES: f32 = 5.0;

/// Space between two facts in the row.
const GAP: f32 = 24.0;

/// Draws the email and the phone of `customer`, those that are not empty, in one row that wraps, and the notes, which start
/// at their top in each `visit`.
pub(super) fn show(ui: &mut Ui, customer: &Customer, visit: u64) {
    let details = &customer.details;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        fact(ui, customer, Kind::Email, details.email(), &t!("customer.copy_email"));
        fact(ui, customer, Kind::Phone, details.phone(), &t!("customer.copy_phone"));
    });
    let id = Id::unique(("customer notes", customer.id, visit));
    super::super::note::show(ui, id, details.notes(), NOTE_LINES);
}

/// One fact: the icon of `kind` in the weak colour, `text` and, right after it, the button `copy` that copies it; nothing
/// for an empty text. The three are one block of the row, which wraps as a whole, and has an id of its own, made from the
/// customer and `kind`: the focus stays on a button when the other fact comes or goes. A text longer than the row is cut,
/// not the icon or the button. A screen reader hears the name of `kind` and the text, not the icon.
fn fact(ui: &mut Ui, customer: &Customer, kind: Kind, text: &str, copy: &str) {
    if text.is_empty() {
        return;
    }
    let id = Id::unique(("customer fact", customer.id, kind.key()));
    let weak = ui.visuals().weak_text_color();
    let inner = ui.spacing().item_spacing.x.min(8.0);
    let font = TextStyle::Body.resolve(ui.style());
    let icon = ui
        .painter()
        .layout_no_wrap(contact::glyph(kind).to_owned(), font.clone(), weak);
    let wanted = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, ui.visuals().text_color())
        .size()
        .x;
    // The row's whole width: a block of this width starts a row of its own.
    let button = button_width(ui, COPY).max(MIN_TOUCH);
    let row = ui.max_rect().width();
    let icon_width = icon.size().x + inner;
    let width = wanted.min((row - button - inner - icon_width).max(0.0));
    let (_, rect) = ui.allocate_space(vec2(icon_width + width + inner + button, MIN_TOUCH));
    let mut place = ui.new_child(
        UiBuilder::new()
            .scope_id(id)
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    place.spacing_mut().item_spacing.x = inner;
    // Painted, not a label: it has no node for a screen reader.
    let (slot, _) = place.allocate_exact_size(icon.size(), Sense::hover());
    place.painter().galley(slot.min, icon, weak);
    place.allocate_ui_with_layout(vec2(width, MIN_TOUCH), Layout::left_to_right(Align::Center), |ui| {
        // A text cut to the room does not end before it.
        ui.set_min_width(width);
        let value = ui.add(Label::new(text).truncate());
        value.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), contact::spoken(kind, text)));
    });
    let copy_button = place.add(Button::new(COPY).min_size(Vec2::splat(MIN_TOUCH)));
    copy_button.widget_info(|| egui::WidgetInfo::labeled(Role::Button, place.is_enabled(), copy));
    keep_focus_in_view(&copy_button);
    if copy_button.on_hover_text(copy).clicked() {
        place.ctx().copy_text(text.to_owned());
    }
}
