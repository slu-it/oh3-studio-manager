//! The delete confirmation of a studio, a booking type or a booking: names what is lost and how many bookings it
//! concerns, and Cancel is the default (`docs/safety.md`).

use egui::{Id, Modal, RichText, vec2};
use oh3_core::{BookingId, BookingType, Studio};
use rust_i18n::t;

use super::Step;
use super::buttons::{Choice, Look, button_row};
use crate::store::{CountOf, StoreCommand};

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Space between the dialog's edge and its content.
const PADDING: f32 = 20.0;

/// What a confirmation deletes; the name shown is the one at the moment it opened.
#[derive(Debug)]
pub(super) enum Target {
    Studio(Studio),
    Type(BookingType),
    /// A booking, named by `label` (its title, else its customer, else its time) and `date` (the long day label).
    Booking {
        id: BookingId,
        label: String,
        date: String,
    },
}

impl Target {
    /// What to count the bookings of; a booking has nothing to count.
    pub(super) fn of(&self) -> Option<CountOf> {
        match self {
            Self::Studio(studio) => Some(CountOf::Studio(studio.id)),
            Self::Type(kind) => Some(CountOf::Type(kind.id)),
            Self::Booking { .. } => None,
        }
    }

    fn title(&self) -> String {
        match self {
            Self::Studio(_) => t!("studio.delete_title"),
            Self::Type(_) => t!("type.delete_title"),
            Self::Booking { .. } => t!("booking.delete_title"),
        }
        .into_owned()
    }

    fn text(&self) -> String {
        match self {
            Self::Studio(studio) => t!("studio.delete_text", name = studio.name.as_str()),
            Self::Type(kind) => t!("type.delete_text", name = kind.name.as_str()),
            Self::Booking { label, date, .. } => t!("booking.delete_text", label = label, date = date),
        }
        .into_owned()
    }

    /// The second line for `count` bookings, if there is one: a studio's bookings are deleted with it, a type's lose
    /// the type.
    fn count_line(&self, count: u64) -> Option<String> {
        let line = match (self, count) {
            (Self::Studio(_), 0) | (Self::Booking { .. }, _) => return None,
            (Self::Studio(_), 1) => t!("studio.delete_count_one"),
            (Self::Studio(_), n) => t!("studio.delete_count_many", count = n),
            (Self::Type(_), 0) => t!("type.delete_count_none"),
            (Self::Type(_), 1) => t!("type.delete_count_one"),
            (Self::Type(_), n) => t!("type.delete_count_many", count = n),
        };
        Some(line.into_owned())
    }

    fn command(&self) -> StoreCommand {
        match self {
            Self::Studio(studio) => StoreCommand::Delete(studio.id),
            Self::Type(kind) => StoreCommand::DeleteType(kind.id),
            Self::Booking { id, .. } => StoreCommand::DeleteBooking(*id),
        }
    }
}

/// An open confirmation to delete `target`.
#[derive(Debug)]
pub(super) struct ConfirmDelete {
    target: Target,
}

impl ConfirmDelete {
    pub(super) fn new(target: Target) -> Self {
        Self { target }
    }

    pub(super) fn of(&self) -> Option<CountOf> {
        self.target.of()
    }

    /// Draws the dialog; `count` is the number of bookings the app last counted for this target, if it has.
    pub(super) fn show(&mut self, ctx: &egui::Context, count: Option<u64>) -> Step {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("confirm_delete")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH - 2.0 * PADDING);
            ui.label(RichText::new(self.target.title()).heading().strong());
            ui.label(self.target.text());
            // The line's height is reserved until it arrives (or for good when there is none), so the buttons do not
            // move; a booking has no such line.
            if let Some(line) = count.and_then(|count| self.target.count_line(count)) {
                ui.label(line);
            } else if self.target.of().is_some() {
                let blank =
                    egui::WidgetText::from(" ").into_galley(ui, None, ui.available_width(), egui::TextStyle::Body);
                ui.allocate_space(vec2(0.0, blank.size().y));
            }
            ui.add_space(ui.spacing().item_spacing.y);
            // The default answer is the harmless one, so it is the emphasised one.
            let cancel = Choice::new(t!("action.cancel"), Look::Emphasised);
            let delete = Choice::new(t!("action.delete"), Look::Destructive);
            let (cancel, delete) = button_row(ui, &cancel, &delete);
            if cancel.clicked() {
                step = Step::Close(None);
            }
            if delete.clicked() {
                step = Step::Close(Some(self.target.command()));
            }
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }
}
