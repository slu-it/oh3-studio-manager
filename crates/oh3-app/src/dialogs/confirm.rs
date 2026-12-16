//! The delete confirmation of a studio, an entry type or an entry: names what is lost and how many entries it
//! concerns, and Cancel is the default (`docs/safety.md`).

use egui::{Id, Modal, RichText, vec2};
use oh3_core::{CustomerId, EntryId, EntryType, Studio};
use oh3_storage::Upcoming;
use rust_i18n::t;

use super::buttons::{Choice, Look, button_alone, button_row};
use super::enter::enter_pressed;
use super::{Known, Step};
use crate::store::{CountOf, StoreCommand};

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Space between the dialog's edge and its content.
const PADDING: f32 = 20.0;

/// What a confirmation deletes; the name shown is the one at the moment it opened.
#[derive(Debug)]
pub(super) enum Target {
    Studio(Studio),
    Type(EntryType),
    /// An entry, named by `label` (its title, else its time) and `date` (the long day label).
    Entry {
        id: EntryId,
        label: String,
        date: String,
    },
    /// A customer, to be archived; what they still have from today on blocks it.
    Customer {
        id: CustomerId,
        name: String,
    },
}

impl Target {
    /// What to count the entries of; an entry has nothing to count.
    pub(super) fn of(&self) -> Option<CountOf> {
        match self {
            Self::Studio(studio) => Some(CountOf::Studio(studio.id)),
            Self::Type(kind) => Some(CountOf::Type(kind.id)),
            Self::Entry { .. } | Self::Customer { .. } => None,
        }
    }

    fn title(&self, blocked: Option<Upcoming>) -> String {
        match self {
            Self::Customer { .. } if blocked.is_some() => t!("customer.blocked_title"),
            Self::Studio(_) => t!("studio.delete_title"),
            Self::Type(_) => t!("type.delete_title"),
            Self::Entry { .. } => t!("entry.delete_title"),
            Self::Customer { .. } => t!("customer.delete_title"),
        }
        .into_owned()
    }

    fn text(&self, blocked: Option<Upcoming>) -> String {
        match self {
            Self::Customer { name, .. } if let Some(upcoming) = blocked => {
                t!("customer.blocked_text", name = name, items = items(upcoming))
            }
            Self::Studio(studio) => t!("studio.delete_text", name = studio.name.as_str()),
            Self::Type(kind) => t!("type.delete_text", name = kind.name.as_str()),
            Self::Entry { label, date, .. } => t!("entry.delete_text", label = label, date = date),
            Self::Customer { name, .. } => t!("customer.delete_text", name = name),
        }
        .into_owned()
    }

    /// The second line for `count` entries, if there is one: a studio's entries are deleted with it, a type's lose
    /// the type.
    fn count_line(&self, count: u64) -> Option<String> {
        let line = match (self, count) {
            (Self::Studio(_), 0) | (Self::Entry { .. } | Self::Customer { .. }, _) => return None,
            (Self::Studio(_), 1) => t!("studio.delete_count_one"),
            (Self::Studio(_), n) => t!("studio.delete_count_many", count = n),
            (Self::Type(_), 0) => t!("type.delete_count_none"),
            (Self::Type(_), 1) => t!("type.delete_count_one"),
            (Self::Type(_), n) => t!("type.delete_count_many", count = n),
        };
        Some(line.into_owned())
    }

    fn command(&self, known: &Known<'_>) -> StoreCommand {
        match self {
            Self::Studio(studio) => StoreCommand::Delete(studio.id),
            Self::Type(kind) => StoreCommand::DeleteType(kind.id),
            Self::Entry { id, .. } => StoreCommand::DeleteEntry(*id),
            Self::Customer { id, .. } => StoreCommand::ArchiveCustomer(*id, known.today, known.now),
        }
    }
}

/// What the customer dialog knows about the check of the customer's upcoming items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The worker has not answered.
    Checking,
    /// Nothing is upcoming: the customer can be deleted.
    Free,
    /// This much is upcoming: the customer cannot be deleted.
    Blocked(Upcoming),
    /// The worker could not check.
    Failed,
}

/// "1 Buchung und 2 Termine": what `upcoming` counts, a part with 0 left out.
fn items(upcoming: Upcoming) -> String {
    let bookings = match upcoming.bookings {
        0 => None,
        1 => Some(t!("customer.items_bookings_one")),
        count => Some(t!("customer.items_bookings_many", count = count)),
    };
    let entries = match upcoming.entries {
        0 => None,
        1 => Some(t!("customer.items_entries_one")),
        count => Some(t!("customer.items_entries_many", count = count)),
    };
    [bookings, entries]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(&t!("customer.items_and"))
}

/// An open confirmation to delete `target`.
#[derive(Debug)]
pub(super) struct ConfirmDelete {
    target: Target,
    /// Set when the worker could not check a customer's upcoming items: the dialog stops waiting for the answer.
    check_failed: bool,
}

impl ConfirmDelete {
    pub(super) fn new(target: Target) -> Self {
        Self {
            target,
            check_failed: false,
        }
    }

    /// Where the check of the customer stands, given what the app last heard; `None` for another target.
    fn phase(&self, known: &Known<'_>) -> Option<Phase> {
        let Target::Customer { id, .. } = &self.target else {
            return None;
        };
        let answer = known.customer_upcoming.filter(|(answered, _)| answered == id);
        Some(match answer {
            Some((_, upcoming)) if upcoming.bookings + upcoming.entries > 0 => Phase::Blocked(upcoming),
            Some(_) => Phase::Free,
            None if self.check_failed => Phase::Failed,
            None => Phase::Checking,
        })
    }

    /// The worker could not check the customer's upcoming items.
    pub(super) fn check_failed(&mut self) {
        self.check_failed = true;
    }

    pub(super) fn of(&self) -> Option<CountOf> {
        self.target.of()
    }

    /// Draws the dialog; `count` is the number of entries the app last counted for this target, if it has.
    pub(super) fn show(&mut self, ctx: &egui::Context, count: Option<u64>, known: &Known<'_>) -> Step {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let phase = self.phase(known);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("confirm_delete")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH - 2.0 * PADDING);
            let blocked = match phase {
                Some(Phase::Blocked(upcoming)) => Some(upcoming),
                _ => None,
            };
            ui.label(RichText::new(self.target.title(blocked)).heading().strong());
            ui.label(self.target.text(blocked));
            if blocked.is_some() {
                ui.add_space(ui.spacing().item_spacing.y);
                // The only answer: Enter and Escape press it too.
                let close = Choice::new(t!("action.close"), Look::Emphasised);
                if button_alone(ui, &close).clicked() || ui.input(enter_pressed) {
                    step = Step::Close(None);
                }
                return;
            }
            // The line's height is reserved until it arrives (or for good when there is none), so the buttons do not
            // move; an entry has no such line. A customer's line is the failure to check, which may wrap.
            let failed = t!("customer.check_failed");
            if phase == Some(Phase::Failed) {
                ui.label(&*failed);
            } else if let Some(line) = count.and_then(|count| self.target.count_line(count)) {
                ui.label(line);
            } else if self.target.of().is_some() || phase.is_some() {
                let reserve = if phase.is_some() { &*failed } else { " " };
                let blank =
                    egui::WidgetText::from(reserve).into_galley(ui, None, ui.available_width(), egui::TextStyle::Body);
                ui.allocate_space(vec2(0.0, blank.size().y));
            }
            ui.add_space(ui.spacing().item_spacing.y);
            // The default answer is the harmless one, so it is the emphasised one.
            let cancel = Choice::new(t!("action.cancel"), Look::Emphasised);
            let allowed = phase.is_none_or(|phase| phase == Phase::Free);
            let delete = Choice::new(t!("action.delete"), Look::Destructive).enabled(allowed);
            let (cancel, delete) = button_row(ui, &cancel, &delete);
            if cancel.clicked() {
                step = Step::Close(None);
            }
            if delete.clicked() {
                step = Step::Close(Some(self.target.command(known)));
            }
        });
        if step == Step::Open && super::escape_pressed(ctx, &response) {
            step = Step::Close(None);
        }
        step
    }
}
