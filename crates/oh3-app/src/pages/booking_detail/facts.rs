//! The booking's data under its title: the customer, the day and the people in a row that wraps, and the note.

use egui::{Label, ScrollArea, TextStyle, Ui};
use oh3_core::Booking;

use crate::app::directory::Directory;
use crate::booking_text::people;
use crate::calendar::format;
use crate::dialogs::Dialogs;
use crate::widgets::customer_picker::name_of;
use crate::widgets::link;

/// Space between two facts in the row.
const GAP: f32 = 24.0;
/// How many lines of the note show; the others scroll.
const NOTE_LINES: f32 = 3.0;

/// Draws the facts of `booking`. A click on the customer opens their sheet, until customers have a page; a deleted one, and
/// one the app does not know yet, is plain text.
pub(super) fn show(ui: &mut Ui, booking: &Booking, directory: &Directory, dialogs: &mut Dialogs) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let name = name_of(directory, Some(booking.customer));
        match directory.customer(booking.customer) {
            Some(customer) if !customer.archived => {
                if link::show(ui, &name).clicked() {
                    dialogs.open_edit_customer(customer);
                }
            }
            _ => {
                ui.add(Label::new(name).truncate());
            }
        }
        // As a whole on one line: a text in a row that wraps would break between its words.
        ui.add(Label::new(format::day_label(booking.day)).extend());
        if let Some(count) = booking.details.people() {
            ui.add(Label::new(people(count)).extend());
        }
    });
    note(ui, booking.details.note());
}

/// The note, as tall as its lines but at most [`NOTE_LINES`]; nothing for an empty one.
fn note(ui: &mut Ui, note: &str) {
    if note.is_empty() {
        return;
    }
    let height = NOTE_LINES * ui.text_style_height(&TextStyle::Body);
    ui.scope(|ui| {
        // A bar of its own room that shows whenever there is more: the floating one shows only under the pointer.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        ScrollArea::vertical()
            .id_salt("note")
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| ui.label(note));
    });
}
