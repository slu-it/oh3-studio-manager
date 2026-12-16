//! The modal sheets that add or edit a studio, an entry type, an entry, a booking or a customer, and the dialog that
//! confirms deleting one (ADR 0009, ADR 0013, ADR 0014).

mod booking_sheet;
mod buttons;
mod confirm;
#[cfg(test)]
mod confirm_customer_tests;
#[cfg(test)]
mod confirm_tests;
mod customer_sheet;
mod enter;
mod entry_sheet;
mod fields;
#[cfg(test)]
mod layer_tests;
mod name_field;
mod saving;
mod sheet;
#[cfg(test)]
mod sheet_color_tests;
mod sheet_frame;
#[cfg(test)]
mod sheet_layout_tests;
#[cfg(test)]
mod stacked_booking_tests;
#[cfg(test)]
mod stacked_tests;
#[cfg(test)]
mod studio_sheet_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod three_sheets_tests;
mod type_sheet;
#[cfg(test)]
mod type_sheet_tests;

use self::entry_sheet::SaveRequest;
use self::saving::{WaitingSheet as _, answer, pending};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookingDraft, BookingId, BookingSummary, CalendarEntry, Customer, CustomerId, EntryDraft, EntryType, Studio,
    TimeRange,
};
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
    pub(crate) directory: &'a Directory,
    /// What the customer last checked still has from today on, for the delete dialog.
    pub(crate) customer_upcoming: Option<(CustomerId, Upcoming)>,
    pub(crate) today: Date,
    /// Now, for the commands that stamp the time (archiving).
    pub(crate) now: Timestamp,
}

/// A sheet that can ask for another one above it, to add a record it then uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    Entry,
    Booking,
}

/// Which modals are open. At most one of each; the window draws them above everything else, in the order of `show`: a
/// sheet opened from another one is above it.
#[derive(Debug, Default)]
pub(crate) struct Dialogs {
    sheet: Option<sheet::Sheet>,
    type_sheet: Option<type_sheet::TypeSheet>,
    entry_sheet: Option<entry_sheet::EntrySheet>,
    booking_sheet: Option<booking_sheet::BookingSheet>,
    customer_sheet: Option<customer_sheet::CustomerSheet>,
    /// The sheet below that asked for the customer sheet and gets the customer saved; `None` for a page.
    customer_for: Option<Asking>,
    /// Whether the entry sheet below asked for the booking sheet and gets the booking saved.
    booking_for_entry: bool,
    confirm: Option<confirm::ConfirmDelete>,
    /// The booking to open next, for the app to take.
    booking_to_open: Option<BookingId>,
    /// How many sheets were opened so far.
    openings: u64,
    /// How many saves were attempted so far, by any sheet: the last one's number is the last attempt's [`SaveId`].
    saves: u64,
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
        if pending(self.customer_sheet.as_ref()) == Some(save) {
            let name = self.customer_sheet.as_ref().map(|sheet| sheet.saved_name().to_owned());
            if let (Ok(SavedId::Customer(id)), Some(name)) = (&result, name) {
                self.customer_added(*id, name);
            }
            answer(&mut self.customer_sheet, result);
        } else if pending(self.booking_sheet.as_ref()) == Some(save) {
            if let Ok(SavedId::Booking(id)) = &result {
                self.booking_added(*id);
            }
            answer(&mut self.booking_sheet, result);
        } else if pending(self.entry_sheet.as_ref()) == Some(save) {
            answer(&mut self.entry_sheet, result);
        }
    }

    /// Hands the customer just saved as `id` with the name `name` to the sheet that asked for the customer sheet, if one did.
    fn customer_added(&mut self, id: CustomerId, name: String) {
        match self.customer_for {
            Some(Asking::Entry) => {
                if let Some(sheet) = &mut self.entry_sheet {
                    sheet.customer_added(id, name);
                }
            }
            Some(Asking::Booking) => {
                if let Some(sheet) = &mut self.booking_sheet {
                    sheet.customer_added(id, name);
                }
            }
            None => {}
        }
    }

    /// Hands the booking just saved as `id` to the entry sheet, if that asked for the booking sheet.
    fn booking_added(&mut self, id: BookingId) {
        let saved = self.booking_sheet.as_ref().and_then(|sheet| sheet.saved_as(id));
        if let (true, Some(sheet), Some((booking, customer))) = (self.booking_for_entry, &mut self.entry_sheet, saved) {
            sheet.booking_added(booking, customer);
        }
    }

    /// The saves that wait for their answers: at most one per open sheet.
    pub(crate) fn pending_saves(&self) -> impl Iterator<Item = SaveId> {
        [
            pending(self.entry_sheet.as_ref()),
            pending(self.booking_sheet.as_ref()),
            pending(self.customer_sheet.as_ref()),
        ]
        .into_iter()
        .flatten()
    }

    /// Opens the sheet for a new booking on `today`, for nobody yet.
    pub(crate) fn open_new_booking(&mut self, today: Date) {
        self.openings += 1;
        self.booking_for_entry = false;
        let draft = BookingDraft::on(today);
        self.booking_sheet = Some(booking_sheet::BookingSheet::add(draft, self.openings));
    }

    /// Opens the sheet for a new booking above the entry sheet, which asks for it and gets it.
    fn add_booking(&mut self, preset: booking_sheet::Preset) {
        self.openings += 1;
        self.booking_for_entry = true;
        self.booking_sheet = Some(booking_sheet::BookingSheet::add_for_entry(preset, self.openings));
    }

    /// Opens the sheet to edit the booking in `summary`; `today` and the customers in `directory` tell whether it may keep
    /// a customer who was deleted.
    pub(crate) fn open_edit_booking(&mut self, summary: &BookingSummary, today: Date, directory: &Directory) {
        let booking = &summary.booking;
        let deleted = directory
            .customer(booking.customer)
            .is_some_and(|customer| customer.archived);
        let tolerated = booking_sheet::live_with_deleted_customer(deleted, booking.status, booking.day, today);
        self.openings += 1;
        self.booking_for_entry = false;
        self.booking_sheet = Some(booking_sheet::BookingSheet::edit(booking, tolerated, self.openings));
    }

    /// The booking the user asked to open from an entry's sheet since the last call, if they did; that sheet is closed.
    pub(crate) fn take_booking_to_open(&mut self) -> Option<BookingId> {
        self.booking_to_open.take()
    }

    /// Opens the sheet for a new customer.
    pub(crate) fn open_new_customer(&mut self) {
        self.add_customer(String::new(), None);
    }

    /// Opens the sheet to edit `customer`.
    pub(crate) fn open_edit_customer(&mut self, customer: &Customer) {
        self.openings += 1;
        self.customer_for = None;
        self.customer_sheet = Some(customer_sheet::CustomerSheet::edit(customer.clone(), self.openings));
    }

    /// Opens the sheet for a new customer named `name`, above the sheet `asking` if one asks.
    fn add_customer(&mut self, name: String, asking: Option<Asking>) {
        self.openings += 1;
        self.customer_for = asking;
        self.customer_sheet = Some(customer_sheet::CustomerSheet::add(name, self.openings));
    }

    /// Opens a customer sheet whose save, sent at `now`, waits for its answer, and returns the attempt: a second sheet
    /// that waits, for tests of several pending saves.
    #[cfg(test)]
    pub(crate) fn open_waiting_customer(&mut self, now: f64) -> SaveId {
        self.open_new_customer();
        let save = next_save(&mut self.saves);
        if let Some(sheet) = &mut self.customer_sheet {
            sheet.saving_mut().start(save, now);
        }
        save
    }

    /// Why the customer sheet's last save failed; `None` while it waits or once it is closed.
    #[cfg(test)]
    pub(crate) fn customer_sheet_failure(&self) -> Option<&Failure> {
        self.customer_sheet.as_ref().and_then(|sheet| sheet.saving().failure())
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
    }

    /// Asks whether to delete the entry type `kind`; the dialog names it as it is now.
    pub(crate) fn ask_delete_type(&mut self, kind: &EntryType) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Type(kind.clone())));
    }

    /// Asks whether to delete the booking in `summary`; the dialog names it, and counts its entries, as they are now.
    pub(crate) fn ask_delete_booking(&mut self, summary: &BookingSummary, directory: &Directory) {
        let booking = &summary.booking;
        let request = booking_sheet::DeleteRequest::new(
            directory,
            (booking.id, Some(booking.customer), booking.day, booking.status),
            summary.entries.len(),
        );
        self.ask_delete_booking_named(request);
    }

    fn ask_delete_booking_named(&mut self, request: booking_sheet::DeleteRequest) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Booking {
            id: request.id,
            customer: request.customer,
            date: crate::calendar::format::day_label(request.day),
            cancelled: request.cancelled,
            entries: request.entries,
        }));
    }

    /// Asks whether to delete `customer`; the dialog names them as they are now and asks the worker what they still have
    /// from today on.
    pub(crate) fn ask_delete_customer(&mut self, customer: &Customer) {
        self.ask_delete_customer_named(customer.id, customer.details.name().to_owned());
    }

    fn ask_delete_customer_named(&mut self, id: CustomerId, name: String) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Customer { id, name }));
    }

    /// The worker could not say what a customer still has: the open delete dialog stops waiting for the answer.
    pub(crate) fn check_failed(&mut self) {
        if let Some(confirm) = &mut self.confirm {
            confirm.check_failed();
        }
    }

    /// Whether any sheet or dialog is open: the keyboard belongs to it.
    pub(crate) fn is_open(&self) -> bool {
        self.sheet.is_some()
            || self.type_sheet.is_some()
            || self.entry_sheet.is_some()
            || self.booking_sheet.is_some()
            || self.customer_sheet.is_some()
            || self.confirm.is_some()
    }

    /// Whether `show` will send a dialog's question to the worker (the target's entry count, a customer's upcoming
    /// items): the app's last answers are older ones, which the dialog must not show.
    pub(crate) fn asking(&self) -> bool {
        self.confirm.as_ref().is_some_and(confirm::ConfirmDelete::asks)
    }

    /// Whether a dialog waits for the worker to check a customer; `upcoming` is the app's last answer.
    pub(crate) fn waits_for_check(&self, upcoming: Option<(CustomerId, Upcoming)>) -> bool {
        self.confirm.as_ref().is_some_and(|confirm| confirm.waits(upcoming))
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
        // Before the sheets: a dialog one of them opens below asks in the next frame, once the app forgot older answers.
        if let Some(question) = self.confirm.as_mut().and_then(|confirm| confirm.ask(known.today)) {
            send(question);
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
            // Every layer that can be above it counts.
            let blocked = self.booking_sheet.is_some() || self.customer_sheet.is_some() || self.confirm.is_some();
            let step = sheet.show(ctx, known, blocked);
            let request = sheet.take_delete();
            let save = sheet.take_save();
            let new_customer = sheet.take_new_customer();
            let new_booking = sheet.take_new_booking();
            let opened = sheet.take_opened();
            if let Step::Close(command) = step {
                self.entry_sheet = None;
                self.booking_to_open = opened;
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
            if let Some(name) = new_customer {
                self.add_customer(name, Some(Asking::Entry));
            }
            if let Some(preset) = new_booking {
                self.add_booking(preset);
            }
        }
        self.show_booking_sheet(ctx, known, &mut send);
        if let Some(sheet) = &mut self.customer_sheet {
            let step = sheet.show(ctx, known, self.confirm.is_some());
            let request = sheet.take_delete();
            let save = sheet.take_save();
            if let Step::Close(command) = step {
                self.customer_sheet = None;
                if let Some(command) = command {
                    send(command);
                }
            } else if let Some(customer_sheet::SaveRequest { editing, customer }) = save {
                // The sheet stays open and locked until the worker answers this attempt.
                let save = next_save(&mut self.saves);
                sheet.saving_mut().start(save, ctx.input(|input| input.time));
                send(StoreCommand::SaveCustomer {
                    save,
                    editing,
                    customer,
                });
            }
            if let Some(request) = request {
                self.ask_delete_customer_named(request.id, request.name);
            }
        }
        if let Some(confirm) = &mut self.confirm
            && let Step::Close(command) = confirm.show(ctx, entry_count, known)
        {
            self.confirm = None;
            if let Some(command) = command {
                // Deleting the entry or archiving the customer closes the sheet it was asked from.
                match command {
                    StoreCommand::DeleteEntry(_) => self.entry_sheet = None,
                    StoreCommand::ArchiveBooking(..) => self.booking_sheet = None,
                    StoreCommand::ArchiveCustomer(..) => self.customer_sheet = None,
                    _ => {}
                }
                send(command);
            }
        }
    }

    /// Draws the booking sheet, if open, and hands what it asks for to `send` and to the dialogs.
    fn show_booking_sheet(&mut self, ctx: &egui::Context, known: &Known<'_>, send: &mut impl FnMut(StoreCommand)) {
        let Some(sheet) = &mut self.booking_sheet else {
            return;
        };
        // Every layer that can be above it counts.
        let blocked = self.customer_sheet.is_some() || self.confirm.is_some();
        let step = sheet.show(ctx, known, blocked);
        let request = sheet.take_delete();
        let save = sheet.take_save();
        let new_customer = sheet.take_new_customer();
        if let Step::Close(command) = step {
            self.booking_sheet = None;
            if let Some(command) = command {
                send(command);
            }
        } else if let Some(booking_sheet::SaveRequest { editing, booking }) = save {
            // The sheet stays open and locked until the worker answers this attempt.
            let save = next_save(&mut self.saves);
            sheet.saving_mut().start(save, ctx.input(|input| input.time));
            // A dropdown or the month picker is a popup of its own: it would stay usable over the locked sheet.
            egui::Popup::close_all(ctx);
            send(StoreCommand::SaveBooking { save, editing, booking });
        }
        if let Some(request) = request {
            self.ask_delete_booking_named(request);
        }
        if let Some(name) = new_customer {
            self.add_customer(name, Some(Asking::Booking));
        }
    }
}

/// Counts one more attempt to save in `saves` and returns its id.
fn next_save(saves: &mut u64) -> SaveId {
    *saves += 1;
    SaveId(*saves)
}

/// Whether the user pressed Escape for this modal, which is the only way a modal closes besides its buttons: a click
/// on the backdrop (`ModalResponse::backdrop_response`) is ignored, so text typed is not lost by a stray click. Only a
/// first press counts: the repeats of a held key would close the sheet below next.
///
/// A modal that can have another layer above it must ask for that first: in the frame after the layer opened, egui still
/// calls the lower modal the top one.
///
/// Measured in a kittest: a focused single-line `TextEdit` does not consume Escape (so the modal sees it), and Enter in it
/// ends its focus (`lost_focus`) with the key still readable as pressed, so the same frame can act on both.
fn escape_pressed<T>(ctx: &egui::Context, modal: &egui::ModalResponse<T>) -> bool {
    modal.is_top_modal
        && !modal.any_popup_open
        && ctx.input(|input| enter::first_press(input, egui::Key::Escape))
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}
