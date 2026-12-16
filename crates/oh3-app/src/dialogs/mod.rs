//! The modal sheets that add a studio, an entry type or an entry or edit one, and the dialog that confirms deleting
//! one (ADR 0009, ADR 0013).

mod buttons;
mod confirm;
#[cfg(test)]
mod confirm_customer_tests;
#[cfg(test)]
mod confirm_tests;
mod enter;
mod entry_sheet;
mod fields;
mod name_field;
mod saving;
mod sheet;
#[cfg(test)]
mod sheet_color_tests;
mod sheet_frame;
#[cfg(test)]
mod sheet_layout_tests;
#[cfg(test)]
mod studio_sheet_tests;
#[cfg(test)]
mod tests;
mod type_sheet;
#[cfg(test)]
mod type_sheet_tests;

use self::entry_sheet::SaveRequest;
#[cfg(test)]
use self::saving::SaveState;
use self::saving::{WaitingSheet as _, answer, pending};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{CalendarEntry, Customer, CustomerId, EntryDraft, EntryType, Studio, TimeRange};
use oh3_storage::Upcoming;

use crate::app::directory::Directory;
use crate::store::{CountOf, Failure, SaveId, SavedId, StoreCommand};

/// What the user did with a modal this frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Still open.
    Open,
    /// Closed, with the command to send if there is one.
    Close(Option<StoreCommand>),
}

/// What the app last confirmed, for the sheets to draw from: the studios and entry types in the user's order and the
/// entries of the current watch (the entry sheet's overlap warning looks for the draft's day in them), and today.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Known<'a> {
    pub(crate) studios: &'a [Studio],
    pub(crate) entry_types: &'a [EntryType],
    pub(crate) entries: &'a [CalendarEntry],
    /// All customers and bookings, found by id.
    #[expect(dead_code, reason = "the sheets' pickers, which read it, follow")]
    pub(crate) directory: &'a Directory,
    /// What the customer last checked still has from today on, for the delete dialog.
    pub(crate) customer_upcoming: Option<(CustomerId, Upcoming)>,
    pub(crate) today: Date,
    /// Now, for the commands that stamp the time (archiving).
    pub(crate) now: Timestamp,
}

/// Which modals are open. At most one of each; the window draws them above everything else.
#[derive(Debug, Default)]
pub(crate) struct Dialogs {
    sheet: Option<sheet::Sheet>,
    type_sheet: Option<type_sheet::TypeSheet>,
    entry_sheet: Option<entry_sheet::EntrySheet>,
    confirm: Option<confirm::ConfirmDelete>,
    /// What the dialogs opened since the last frame want counted; `show` asks the worker.
    count_requests: Vec<CountOf>,
    /// The customers the dialogs opened since the last frame want checked; `show` asks the worker.
    check_requests: Vec<CustomerId>,
    /// How many sheets were opened so far.
    openings: u64,
    /// How many saves were attempted so far, by any sheet: the last one's number is the last attempt's [`SaveId`].
    saves: u64,
    /// A second sheet that waits for its save, for tests of several pending saves.
    // Until the customer and booking sheets exist only the entry sheet waits. It goes through the same `next_save`,
    // `pending` and `answer` as the entry sheet; only its drawing is missing.
    #[cfg(test)]
    stand_in: Option<SaveState>,
}

impl Dialogs {
    /// Opens the sheet for a new studio.
    pub(crate) fn open_new(&mut self) {
        self.open(sheet::Mode::New);
    }

    /// Opens the sheet for renaming `studio`.
    pub(crate) fn open_edit(&mut self, studio: &Studio) {
        self.open(sheet::Mode::Edit(studio.clone()));
    }

    fn open(&mut self, mode: sheet::Mode) {
        self.openings += 1;
        self.sheet = Some(sheet::Sheet::new(mode, self.openings));
    }

    /// Opens the sheet for a new entry type.
    pub(crate) fn open_new_type(&mut self) {
        self.open_type(type_sheet::Mode::New);
    }

    /// Opens the sheet for editing the entry type `kind`.
    pub(crate) fn open_edit_type(&mut self, kind: &EntryType) {
        self.open_type(type_sheet::Mode::Edit(kind.clone()));
    }

    fn open_type(&mut self, mode: type_sheet::Mode) {
        self.openings += 1;
        self.type_sheet = Some(type_sheet::TypeSheet::new(mode, self.openings));
    }

    /// Opens the sheet for a new entry, filled in as `draft`.
    pub(crate) fn open_new_entry(&mut self, draft: EntryDraft) {
        self.open_entry(None, None, draft);
    }

    /// Opens the sheet to edit `entry`.
    pub(crate) fn open_edit_entry(&mut self, entry: &CalendarEntry) {
        self.open_entry(Some(entry.id), Some(entry.time), EntryDraft::from_entry(entry));
    }

    fn open_entry(
        &mut self,
        editing: Option<oh3_core::EntryId>,
        stored: Option<oh3_core::TimeRange>,
        draft: EntryDraft,
    ) {
        self.openings += 1;
        self.entry_sheet = Some(entry_sheet::EntrySheet::new(editing, stored, draft, self.openings));
    }

    /// The worker's answer to the save `save`.
    /// The sheet that waits for it closes on success and shows the failure otherwise; an answer to any other attempt
    /// (an earlier one, or of a sheet that is gone) changes nothing.
    pub(crate) fn saved(&mut self, save: SaveId, result: Result<SavedId, Failure>) {
        #[cfg(test)]
        if pending(self.stand_in.as_ref()) == Some(save) {
            answer(&mut self.stand_in, result);
            return;
        }
        if pending(self.entry_sheet.as_ref()) == Some(save) {
            answer(&mut self.entry_sheet, result);
        }
    }

    /// The saves that wait for their answers: at most one per open sheet.
    pub(crate) fn pending_saves(&self) -> impl Iterator<Item = SaveId> {
        let saves = [pending(self.entry_sheet.as_ref())];
        #[cfg(test)]
        let saves = [saves[0], pending(self.stand_in.as_ref())];
        saves.into_iter().flatten()
    }

    /// Opens the stand-in for a second sheet, its save sent at `now`, and returns the attempt it waits for.
    #[cfg(test)]
    pub(crate) fn open_stand_in(&mut self, now: f64) -> SaveId {
        let save = next_save(&mut self.saves);
        self.stand_in.insert(SaveState::default()).start(save, now);
        save
    }

    /// Why the stand-in's save failed; `None` while it waits or once it is closed.
    #[cfg(test)]
    pub(crate) fn stand_in_failure(&self) -> Option<&Failure> {
        self.stand_in.as_ref().and_then(SaveState::failure)
    }

    /// The day the open entry sheet is on: the app watches its entries for the overlap warning.
    pub(crate) fn sheet_day(&self) -> Option<TimeRange> {
        self.entry_sheet.as_ref().map(entry_sheet::EntrySheet::day)
    }

    /// Asks whether to delete the entry the open sheet is editing; the dialog names it as the sheet opened with it.
    fn ask_delete_entry(&mut self, request: entry_sheet::DeleteRequest) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Entry {
            id: request.id,
            label: request.label,
            date: crate::calendar::format::day_label(request.date),
        }));
    }

    /// Asks whether to delete `studio`; the dialog names it as it is now.
    pub(crate) fn ask_delete(&mut self, studio: &Studio) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Studio(studio.clone())));
        self.count_requests.push(CountOf::Studio(studio.id));
    }

    /// Asks whether to delete the entry type `kind`; the dialog names it as it is now.
    pub(crate) fn ask_delete_type(&mut self, kind: &EntryType) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Type(kind.clone())));
        self.count_requests.push(CountOf::Type(kind.id));
    }

    /// Asks whether to delete `customer`; the dialog names them as they are now and asks the worker what they still have
    /// from today on.
    pub(crate) fn ask_delete_customer(&mut self, customer: &Customer) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Customer {
            id: customer.id,
            name: customer.details.name().to_owned(),
        }));
        self.check_requests.push(customer.id);
    }

    /// The worker could not say what a customer still has: the open delete dialog stops waiting for the answer.
    pub(crate) fn check_failed(&mut self) {
        if let Some(confirm) = &mut self.confirm {
            confirm.check_failed();
        }
    }

    /// Whether any sheet or dialog is open: the keyboard belongs to it.
    pub(crate) fn is_open(&self) -> bool {
        self.sheet.is_some() || self.type_sheet.is_some() || self.entry_sheet.is_some() || self.confirm.is_some()
    }

    /// Whether a dialog opened since the last frame, so that `show` asks for a count: the app's last count is an older
    /// one, which the dialog must not show.
    pub(crate) fn counting(&self) -> bool {
        !self.count_requests.is_empty()
    }

    /// Whether a dialog opened since the last frame that asks for a customer's upcoming items, so that `show` asks the
    /// worker: the app's last answer is an older one, which the dialog must not show.
    pub(crate) fn checking(&self) -> bool {
        !self.check_requests.is_empty()
    }

    /// Draws whatever is open and hands the commands the user confirmed to `send`. `entry_count` is the app's last
    /// entry count, `known` what it last confirmed.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        entry_count: Option<(CountOf, u64)>,
        known: &Known<'_>,
        mut send: impl FnMut(StoreCommand),
    ) {
        for of in self.count_requests.drain(..) {
            send(StoreCommand::CountEntries(of));
        }
        for id in self.check_requests.drain(..) {
            send(StoreCommand::CheckCustomer(id, known.today));
        }
        if let Some(sheet) = &mut self.sheet
            && let Step::Close(command) = sheet.show(ctx)
        {
            self.sheet = None;
            if let Some(command) = command {
                send(command);
            }
        }
        if let Some(sheet) = &mut self.type_sheet
            && let Step::Close(command) = sheet.show(ctx, known.entry_types)
        {
            self.type_sheet = None;
            if let Some(command) = command {
                send(command);
            }
        }
        if let Some(sheet) = &mut self.entry_sheet {
            let step = sheet.show(ctx, known, self.confirm.is_some());
            let request = sheet.take_delete();
            let save = sheet.take_save();
            if let Step::Close(command) = step {
                self.entry_sheet = None;
                if let Some(command) = command {
                    send(command);
                }
            } else if let Some(SaveRequest { editing, entry }) = save {
                // The sheet stays open and locked until the worker answers this attempt.
                let save = next_save(&mut self.saves);
                sheet.saving_mut().start(save, ctx.input(|input| input.time));
                // A dropdown or the month picker is a popup of its own: it would stay usable over the locked sheet.
                egui::Popup::close_all(ctx);
                send(StoreCommand::SaveEntry { save, editing, entry });
            }
            if let Some(request) = request {
                self.ask_delete_entry(request);
            }
        }
        if let Some(confirm) = &mut self.confirm
            && let Step::Close(command) = confirm.show(ctx, counted(entry_count, confirm.of()), known)
        {
            self.confirm = None;
            if let Some(command) = command {
                // Deleting the entry closes the sheet it was asked from.
                if matches!(command, StoreCommand::DeleteEntry(_)) {
                    self.entry_sheet = None;
                }
                send(command);
            }
        }
    }
}

/// Counts one more attempt to save in `saves` and returns its id.
fn next_save(saves: &mut u64) -> SaveId {
    *saves += 1;
    SaveId(*saves)
}

/// The number of entries in `count` if it counted `of`; a count of something else is an older one.
fn counted(count: Option<(CountOf, u64)>, of: Option<CountOf>) -> Option<u64> {
    let of = of?;
    count.filter(|(counted, _)| *counted == of).map(|(_, n)| n)
}

/// Whether the user pressed Escape for this modal, which is the only way a modal closes besides its buttons: a click
/// on the backdrop (`ModalResponse::backdrop_response`) is ignored, so text typed is not lost by a stray click.
///
/// Measured in a kittest: a focused single-line `TextEdit` does not consume Escape (so the modal sees it), and Enter in it
/// ends its focus (`lost_focus`) with the key still readable as pressed, so the same frame can act on both.
fn escape_pressed<T>(ctx: &egui::Context, modal: &egui::ModalResponse<T>) -> bool {
    modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}
