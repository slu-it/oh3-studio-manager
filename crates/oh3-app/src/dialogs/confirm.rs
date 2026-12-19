//! The delete confirmation of a studio, an entry type, an entry, a customer or a booking: names what is lost and how many
//! entries it concerns, and Cancel is the default (`docs/safety.md`). A customer and a booking are archived, a customer
//! only after the worker said that nothing is upcoming for them (ADR 0014).

use egui::{Id, Modal, RichText, vec2};
use jiff::civil::Date;
use oh3_core::{BookingId, CustomerId, EntryId, EntryType, Studio};
use oh3_storage::Upcoming;
use rust_i18n::t;

use super::buttons::{Choice, Look, button_alone, button_row};
use super::enter::enter_pressed;
use super::{Known, Step};
use oh3_ui::store::{CountOf, StoreCommand};

/// The dialog's width, in points.
const WIDTH: f32 = 400.0;
/// Space between the dialog's edge and its content.
const PADDING: f32 = 20.0;

/// What a confirmation deletes; the name shown is the one at the moment it opened.
#[derive(Debug)]
pub(super) enum Target {
    Studio(Studio),
    Type(EntryType),
    /// An entry, named by `label` (its title, else its customer, else its time) and `date` (the long day label).
    Entry {
        id: EntryId,
        label: String,
        date: String,
    },
    /// A booking, to be archived, named by its `customer` and `date` (the long day label); its `entries` go with it: out
    /// of the calendar, or, if it is `cancelled` and they are not in it, deleted too.
    Booking {
        id: BookingId,
        customer: String,
        date: String,
        cancelled: bool,
        entries: usize,
    },
    /// A customer, to be archived; what they still have from today on blocks it.
    Customer {
        id: CustomerId,
        name: String,
    },
}

impl Target {
    /// What to count the entries of; an entry has nothing to count.
    fn of(&self) -> Option<CountOf> {
        match self {
            Self::Studio(studio) => Some(CountOf::Studio(studio.id)),
            Self::Type(kind) => Some(CountOf::Type(kind.id)),
            Self::Entry { .. } | Self::Booking { .. } | Self::Customer { .. } => None,
        }
    }

    fn title(&self, phase: Option<Phase>) -> String {
        match self {
            Self::Customer { .. } if let Some(Phase::Blocked(_)) = phase => t!("customer.blocked_title"),
            Self::Studio(_) => t!("studio.delete_title"),
            Self::Type(_) => t!("type.delete_title"),
            Self::Entry { .. } => t!("entry.delete_title"),
            Self::Booking { .. } => t!("booking.delete_title"),
            Self::Customer { .. } => t!("customer.delete_title"),
        }
        .into_owned()
    }

    fn text(&self, phase: Option<Phase>) -> String {
        match self {
            Self::Customer { name, .. } if let Some(Phase::Blocked(upcoming)) = phase => {
                t!("customer.blocked_text", name = name, items = items(upcoming))
            }
            Self::Customer { .. } if phase == Some(Phase::Failed) => t!("customer.check_failed"),
            Self::Studio(studio) => t!("studio.delete_text", name = studio.name.as_str()),
            Self::Type(kind) => t!("type.delete_text", name = kind.name.as_str()),
            Self::Entry { label, date, .. } => t!("entry.delete_text", label = label, date = date),
            Self::Booking { customer, date, .. } => t!("booking.delete_text", customer = customer, date = date),
            Self::Customer { name, .. } => t!("customer.delete_text", name = name),
        }
        .into_owned()
    }

    /// The second line for `count` entries, if there is one: a studio's entries are deleted with it, a type's lose
    /// the type.
    fn count_line(&self, count: u64) -> Option<String> {
        let line = match (self, count) {
            (Self::Studio(_), 0) | (Self::Entry { .. } | Self::Booking { .. } | Self::Customer { .. }, _) => {
                return None;
            }
            (Self::Studio(_), 1) => t!("studio.delete_count_one"),
            (Self::Studio(_), n) => t!("studio.delete_count_many", count = n),
            (Self::Type(_), 0) => t!("type.delete_count_none"),
            (Self::Type(_), 1) => t!("type.delete_count_one"),
            (Self::Type(_), n) => t!("type.delete_count_many", count = n),
        };
        Some(line.into_owned())
    }

    /// The second line of a target that knows its entries itself, as a booking does: they disappear with it.
    fn own_line(&self) -> Option<String> {
        let Self::Booking { cancelled, entries, .. } = self else {
            return None;
        };
        match (cancelled, entries) {
            (_, 0) => None,
            (false, 1) => Some(t!("booking.delete_count_one").into_owned()),
            (false, n) => Some(t!("booking.delete_count_many", count = n).into_owned()),
            (true, 1) => Some(t!("booking.delete_cancelled_one").into_owned()),
            (true, n) => Some(t!("booking.delete_cancelled_many", count = n).into_owned()),
        }
    }

    fn command(&self, known: &Known<'_>) -> StoreCommand {
        match self {
            Self::Studio(studio) => StoreCommand::Delete(studio.id),
            Self::Type(kind) => StoreCommand::DeleteType(kind.id),
            Self::Entry { id, .. } => StoreCommand::DeleteEntry(*id),
            Self::Booking { id, .. } => StoreCommand::ArchiveBooking(*id, known.now),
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

/// "1 Buchung und 2 Kalendereinträge": what `upcoming` counts, a part with 0 left out.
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

/// Where the dialog's question to the worker is: how many entries the target has, or what is upcoming for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Question {
    /// Not sent, so whatever answer the app has is an older one.
    Open,
    Sent,
    /// The worker could not answer.
    Failed,
}

/// An open confirmation to delete `target`.
#[derive(Debug)]
pub(super) struct ConfirmDelete {
    target: Target,
    question: Question,
}

impl ConfirmDelete {
    pub(super) fn new(target: Target) -> Self {
        Self {
            target,
            question: Question::Open,
        }
    }

    /// Whether the question to the worker is still to be sent.
    pub(super) fn asks(&self) -> bool {
        self.question == Question::Open
    }

    /// The question to send to the worker, once, if the target has one. From now on an answer counts.
    pub(super) fn ask(&mut self, today: Date) -> Option<StoreCommand> {
        if !self.asks() {
            return None;
        }
        self.question = Question::Sent;
        match &self.target {
            Target::Customer { id, .. } => Some(StoreCommand::CheckCustomer(*id, today)),
            target => target.of().map(StoreCommand::CountEntries),
        }
    }

    /// The app's last answer, unless it is from before this dialog's question was sent.
    fn own<T>(&self, answer: Option<T>) -> Option<T> {
        answer.filter(|_| !self.asks())
    }

    /// Where the check of the customer stands, given what the app last heard (`upcoming`); `None` for another target.
    fn phase(&self, upcoming: Option<(CustomerId, Upcoming)>) -> Option<Phase> {
        let Target::Customer { id, .. } = &self.target else {
            return None;
        };
        let answer = self.own(upcoming).filter(|(answered, _)| answered == id);
        Some(match answer {
            Some((_, upcoming)) if upcoming.bookings + upcoming.entries > 0 => Phase::Blocked(upcoming),
            Some(_) => Phase::Free,
            None if self.question == Question::Failed => Phase::Failed,
            None => Phase::Checking,
        })
    }

    /// Whether the dialog cannot go on before the worker answers, given what the app last heard (`upcoming`).
    pub(super) fn waits(&self, upcoming: Option<(CustomerId, Upcoming)>) -> bool {
        self.phase(upcoming) == Some(Phase::Checking)
    }

    /// The worker could not answer. A failure from before the question was sent is another one's.
    pub(super) fn check_failed(&mut self) {
        if self.question == Question::Sent {
            self.question = Question::Failed;
        }
    }

    /// The number of entries the app last counted (`count`) if it answers this dialog's question.
    fn counted(&self, count: Option<(CountOf, u64)>) -> Option<u64> {
        let of = self.target.of()?;
        self.own(count)
            .filter(|(counted, _)| *counted == of)
            .map(|(_, count)| count)
    }

    /// Draws the dialog; `count` is the app's last entry count.
    pub(super) fn show(&mut self, ctx: &egui::Context, count: Option<(CountOf, u64)>, known: &Known<'_>) -> Step {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(PADDING);
        let count = self.counted(count);
        let phase = self.phase(known.customer_upcoming);
        let mut step = Step::Open;
        let response = Modal::new(Id::unique("confirm_delete")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH - 2.0 * PADDING);
            ui.label(RichText::new(self.target.title(phase)).heading().strong());
            ui.label(self.target.text(phase));
            if matches!(phase, Some(Phase::Blocked(_))) {
                ui.add_space(ui.spacing().item_spacing.y);
                // The only answer: Enter and Escape press it too.
                let close = Choice::new(t!("action.close"), Look::Emphasised);
                if button_alone(ui, &close).clicked() || ui.input(enter_pressed) {
                    step = Step::Close(None);
                }
                return;
            }
            // The line's height is reserved until it arrives (or for good when there is none), so the buttons do not
            // move; an entry and a customer have no such line, and a booking's is known when it is asked.
            if let Some(line) = count
                .and_then(|count| self.target.count_line(count))
                .or_else(|| self.target.own_line())
            {
                ui.label(line);
            } else if self.target.of().is_some() {
                let blank =
                    egui::WidgetText::from(" ").into_galley(ui, None, ui.available_width(), egui::TextStyle::Body);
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
