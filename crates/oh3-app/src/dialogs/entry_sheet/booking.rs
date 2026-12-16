//! The entry's booking in the sheet: which bookings there are to pick, how one is written, who an entry is for that is
//! taken out of one, and the field: the dropdown and the button that opens the booking.

use egui::accesskit::Role;
use egui::{
    Align, AtomExt as _, Atoms, Button, ComboBox, Id, IdSalt, Layout, Rect, Response, RichText, Sense, TextStyle,
    TextWrapMode, Ui, UiBuilder, WidgetInfo, WidgetText, style::ScrollAnimation, vec2,
};
use jiff::civil::Date;
use oh3_core::{Booking, BookingId, BookingStatus, CustomerId, EntryLink};
use rust_i18n::t;

use super::Form;
use super::ids::Ids;
use crate::app::directory::Directory;
use crate::booking_status;
use crate::dialogs::Known;
use crate::dialogs::booking_sheet::Preset;
use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// Height of the open list: six items without scrolling, each a touch target with the gap below it.
const LIST_HEIGHT: f32 = 6.0 * (MIN_TOUCH + 10.0);

/// What the user picked in the dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// No booking.
    Alone,
    Booking(BookingId),
    /// One still to be added.
    New,
}

/// What the dropdown shows for a booking, in the list or as the current one.
#[derive(Debug)]
struct Shown {
    /// `None`: no booking, or one the app does not know.
    status: Option<BookingStatus>,
    text: String,
}

impl Shown {
    /// `text` alone.
    fn plain(text: impl Into<String>) -> Self {
        Self {
            status: None,
            text: text.into(),
        }
    }

    /// The icon of the status, which stays whole, and the text, which is cut in a row too short for it.
    fn content(&self) -> Atoms<'static> {
        let icon = self.status.map(|status| RichText::new(booking_status::glyph(status)));
        let mut content = Atoms::default();
        if let Some(icon) = icon {
            content.push_right(icon);
        }
        content.push_right(RichText::new(self.text.as_str()).atom_shrink(true));
        content
    }

    /// What a screen reader says: the status by its name, not the icon font's character.
    fn name(&self) -> String {
        match self.status {
            Some(status) => format!("{}, {}", booking_status::name(status), self.text),
            None => self.text.clone(),
        }
    }
}

/// The bookings an entry on `day` can be part of, in the order of the app's list, then `added`, the one just added from
/// the sheet, while the list lacks it. Cancelled ones are left out, but for those in `keep`: the one the entry is in.
fn listed<'a>(
    directory: &'a Directory,
    added: Option<&'a Booking>,
    day: Date,
    keep: &[Option<BookingId>],
) -> Vec<&'a Booking> {
    let added = added.filter(|booking| directory.booking(booking.id).is_none());
    let all = directory.bookings().iter().map(|summary| &summary.booking).chain(added);
    all.filter(|booking| booking.day == day)
        .filter(|booking| booking.status.occupies() || keep.contains(&Some(booking.id)))
        .collect()
}

/// "4 Personen" / "4 people".
pub(super) fn people(count: u16) -> String {
    if count == 1 {
        t!("entry.people_one").into_owned()
    } else {
        t!("entry.people_many", count = count).into_owned()
    }
}

/// A booking as the list shows it: its title if it has one, `customer`, the name of its customer, and how many people come,
/// if known: "Hochzeit, Meier, 4 Personen".
fn text(booking: &Booking, customer: &str) -> String {
    let details = &booking.details;
    let title = Some(details.title().to_owned()).filter(|title| !title.is_empty());
    let parts = [title, Some(customer.to_owned()), details.people().map(people)];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// The customer an entry gets that is taken out of a booking of `customer`: that one. A deleted one only if the entry
/// was for them when the sheet opened (`before`): a deleted customer cannot be given to an entry anew (ADR 0014).
fn after_unlinking(
    directory: &Directory,
    customer: Option<CustomerId>,
    before: Option<CustomerId>,
) -> Option<CustomerId> {
    customer.filter(|&id| {
        let deleted = directory.customer(id).is_some_and(|customer| customer.archived);
        !deleted || before == Some(id)
    })
}

/// The dropdown, as wide as `ui` and labelled by `label`: "no booking", a new one, so that it is in view
/// however many there are, and the `bookings`. It shows `current`, the booking with the id `selected`. Returns its button and what the user picked this frame.
fn dropdown(
    ui: &mut Ui,
    label: Id,
    (selected, current): (Option<BookingId>, &Shown),
    bookings: &[(BookingId, Shown)],
) -> (Response, Option<Choice>) {
    let mut picked = None;
    let none = t!("entry.booking_none");
    let new = RichText::new(t!("entry.booking_new")).color(ui.visuals().hyperlink_color);
    let was_open = ComboBox::is_open(ui.ctx(), ui.make_persistent_id(IdSalt::new("dropdown")));
    let response = ComboBox::from_id_salt("dropdown")
        .width(ui.available_width())
        .height(LIST_HEIGHT)
        .truncate()
        .selected_text(current.content())
        .show_ui(ui, |ui| {
            let alone = ui.selectable_label(selected.is_none(), none);
            if !was_open {
                // egui opens the list where it was scrolled to last.
                alone.scroll_to_me_animation(Some(Align::TOP), ScrollAnimation::none());
            }
            if alone.clicked() {
                picked = Some(Choice::Alone);
            }
            if ui.selectable_label(false, new).clicked() {
                picked = Some(Choice::New);
            }
            for (id, booking) in bookings {
                let chosen = Some(*id) == selected;
                let item = ui.add(Button::selectable(chosen, booking.content()).truncate());
                item.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, booking.name()));
                if item.clicked() {
                    picked = Some(Choice::Booking(*id));
                }
            }
        })
        .response;
    keep_focus_in_view(&response);
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.enabled = response.enabled();
        info.current_text_value = Some(current.name());
        info
    });
    let response = response.labelled_by(label);
    (response, picked)
}

/// The booking in `link`, if it is one.
pub(super) fn booking_in(link: EntryLink) -> Option<BookingId> {
    match link {
        EntryLink::Standalone(_) => None,
        EntryLink::Booking(id) => Some(id),
    }
}

impl Form {
    /// The booking the entry is part of, if any: picked from those of its day. Beside it, while the stored entry is in a
    /// booking, the button that opens that one.
    pub(super) fn booking(&mut self, ui: &mut Ui, known: &Known<'_>, ids: &Ids) {
        let directory = known.directory;
        let label = ui.label(t!("entry.booking"));
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), MIN_TOUCH), Sense::hover());
        let stored = self.editing.and_then(|_| booking_in(self.initial.link));
        let mut field = row;
        let mut button = row;
        if stored.is_some() {
            button.min.x = row.right() - button_width(ui, &t!("entry.booking_open"));
            field.max.x = button.left() - ui.spacing().item_spacing.x;
        }
        self.booking_dropdown(ui, (field, ids.booking, label.id), directory);
        if let Some(stored) = stored {
            let id = ids.booking.with("open");
            self.open_button(ui, (button, id, label.rect), stored, directory);
        }
    }

    /// The dropdown in `rect` with the id `id`, labelled by `label`.
    fn booking_dropdown(&mut self, ui: &mut Ui, (rect, id, label): (Rect, Id, Id), directory: &Directory) {
        let shown = |booking: &Booking| Shown {
            status: Some(booking.status),
            text: text(booking, &self.customer.name(booking.customer, directory)),
        };
        let selected = booking_in(self.draft.link);
        let current = match selected {
            None => Shown::plain(t!("entry.booking_none")),
            Some(id) => self
                .known_booking(id, directory)
                .map_or_else(|| Shown::plain(t!("customer.unknown")), shown),
        };
        let keep = [selected, booking_in(self.initial.link)];
        let bookings: Vec<(BookingId, Shown)> = listed(directory, self.added.as_ref(), self.draft.date, &keep)
            .into_iter()
            .map(|booking| (booking.id, shown(booking)))
            .collect();
        // A child with a fixed id: the hint under the date would change the dropdown's id, and the focus comes back by it.
        let mut ui = ui.new_child(UiBuilder::new().scope_id(id).max_rect(rect));
        let (button, picked) = dropdown(&mut ui, label, (selected, &current), &bookings);
        self.dropdown = Some(button.id);
        match picked {
            Some(Choice::Alone) => self.take_out_of_booking(directory),
            Some(Choice::Booking(id)) => self.draft.link = EntryLink::Booking(id),
            Some(Choice::New) => self.add_booking = true,
            None => {}
        }
    }

    /// The button in `rect` with the id `id` that opens the booking `booking`, disabled while the sheet has changes, which would be lost. The hint
    /// that says so is above it, in the row of the field's `label`: it takes no room, so nothing moves when it comes.
    fn open_button(
        &mut self,
        ui: &mut Ui,
        (rect, id, label): (Rect, Id, Rect),
        booking: BookingId,
        directory: &Directory,
    ) {
        let changed = self.changed();
        let enabled = !changed && directory.booking(booking).is_some();
        // A child, as the dropdown is: the row has its room already, and a widget of `ui` itself would take more below it.
        let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(rect));
        let button = Button::new(t!("entry.booking_open")).min_size(rect.size());
        let button = child.add_enabled(enabled, button);
        keep_focus_in_view(&button);
        if button.clicked() {
            self.open_booking = Some(booking);
        }
        if changed {
            let above = Rect::from_x_y_ranges(label.left()..=rect.right(), label.y_range());
            let layout = Layout::right_to_left(Align::Max);
            let mut ui = ui.new_child(UiBuilder::new().max_rect(above).layout(layout));
            ui.label(RichText::new(t!("entry.booking_open_hint")).small().weak());
        }
    }

    /// The booking `id`, as far as the app knows it: from its list, or as it was just added from here.
    pub(super) fn known_booking<'a>(&'a self, id: BookingId, directory: &'a Directory) -> Option<&'a Booking> {
        let added = self.added.as_ref().filter(|booking| booking.id == id);
        directory.booking(id).map(|summary| &summary.booking).or(added)
    }

    /// What a booking starts with that is added for the entry: its day, and the customer it is for, its own or its
    /// booking's. Not a deleted one, who gets no new bookings.
    pub(super) fn preset(&self, directory: &Directory) -> Preset {
        let customer = match self.draft.link {
            EntryLink::Standalone(customer) => customer,
            EntryLink::Booking(id) => self.known_booking(id, directory).map(|booking| booking.customer),
        };
        let customer = after_unlinking(directory, customer, None);
        Preset {
            day: self.draft.date,
            customer: customer.map(|id| (id, self.customer.name(id, directory))),
        }
    }

    /// Makes the entry one on its own, for the customer of the booking it was part of. Of one on its own it changes nothing.
    fn take_out_of_booking(&mut self, directory: &Directory) {
        if let EntryLink::Booking(id) = self.draft.link {
            let customer = self.known_booking(id, directory).map(|booking| booking.customer);
            // Only a stored entry can be for a deleted customer.
            let stored = self.editing.and_then(|_| directory.customer_of(self.initial.link));
            let before = stored.map(|customer| customer.id);
            self.draft.link = EntryLink::Standalone(after_unlinking(directory, customer, before));
        }
    }
}

/// The width of a button with the text `text`.
fn button_width(ui: &Ui, text: &str) -> f32 {
    let text = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Button);
    text.size().x + 2.0 * ui.spacing().button_padding.x
}

#[cfg(test)]
mod tests;
