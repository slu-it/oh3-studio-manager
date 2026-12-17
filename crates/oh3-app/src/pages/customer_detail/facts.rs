//! The customer's data under the title: email and phone, each with a button that copies it, and the notes.

use egui::accesskit::Role;
use egui::{Align, Button, Id, Label, Layout, TextStyle, Ui, UiBuilder, Vec2, vec2};
use egui_phosphor::regular::COPY;
use oh3_core::Customer;
use rust_i18n::t;

use crate::style::{MIN_TOUCH, button_width, keep_focus_in_view};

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
        fact(ui, customer, "email", details.email(), &t!("customer.copy_email"));
        fact(ui, customer, "phone", details.phone(), &t!("customer.copy_phone"));
    });
    let id = Id::unique(("customer notes", customer.id, visit));
    super::super::note::show(ui, id, details.notes(), NOTE_LINES);
}

/// One fact: `text` and, right after it, the button `copy` that copies it; nothing for an empty text. The pair is one block
/// of the row, which wraps as a whole, and has an id of its own, made from the customer and `which`: the focus stays on a
/// button when the other fact comes or goes. A text longer than the row is cut.
fn fact(ui: &mut Ui, customer: &Customer, which: &str, text: &str, copy: &str) {
    if text.is_empty() {
        return;
    }
    let id = Id::unique(("customer fact", customer.id, which));
    let inner = ui.spacing().item_spacing.x.min(8.0);
    let font = TextStyle::Body.resolve(ui.style());
    let wanted = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, ui.visuals().text_color())
        .size()
        .x;
    // The row's whole width: a block of this width starts a row of its own.
    let button = button_width(ui, COPY).max(MIN_TOUCH);
    let row = ui.max_rect().width();
    let width = wanted.min((row - button - inner).max(0.0));
    let (_, rect) = ui.allocate_space(vec2(width + inner + button, MIN_TOUCH));
    let mut place = ui.new_child(
        UiBuilder::new()
            .scope_id(id)
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    place.spacing_mut().item_spacing.x = inner;
    place.allocate_ui_with_layout(vec2(width, MIN_TOUCH), Layout::left_to_right(Align::Center), |ui| {
        // A text cut to the room does not end before it.
        ui.set_min_width(width);
        ui.add(Label::new(text).truncate());
    });
    let copy_button = place.add(Button::new(COPY).min_size(Vec2::splat(MIN_TOUCH)));
    copy_button.widget_info(|| egui::WidgetInfo::labeled(Role::Button, place.is_enabled(), copy));
    keep_focus_in_view(&copy_button);
    if copy_button.on_hover_text(copy).clicked() {
        place.ctx().copy_text(text.to_owned());
    }
}
