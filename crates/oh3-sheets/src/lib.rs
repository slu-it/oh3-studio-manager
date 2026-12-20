//! The modal sheets that add or edit a studio, an entry type, an entry, a booking or a customer, and the dialog that
//! confirms deleting one (ADR 0009, ADR 0013, ADR 0014, ADR 0022).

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
mod info_icon;
#[cfg(test)]
mod layer_tests;
mod name_field;
mod opening;
mod restore_confirm;
#[cfg(test)]
mod restore_confirm_tests;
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
mod type_sheet_pattern_tests;
#[cfg(test)]
mod type_sheet_save_tests;
#[cfg(test)]
mod type_sheet_staffing_tests;
#[cfg(test)]
mod type_sheet_tests;

rust_i18n::i18n!("../../locales", fallback = "de");

use self::entry_sheet::SaveRequest;
use self::saving::{WaitingSheet as _, answer, pending};
use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{Booking, BookingId, CalendarEntry, CustomerId, EntryType, Planning, Studio, TimeRange};
use oh3_storage::Upcoming;

use oh3_ui::directory::Directory;
use oh3_ui::store::{CountOf, Failure, SaveId, SavedId, StoreCommand};

/// What the user did with a modal this frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Still open.
    Open,
    /// Closed, with the command to send if there is one.
    Close(Option<StoreCommand>),
}

/// What the app last confirmed, for the sheets to draw from: the studios and entry types in the user's order and the
/// entries of the current watch (the entry sheet's overlap warning looks in them for the entries at the draft's time, and its
/// staffing warning for those around the draft's or the kept time, with a break each side), and today.
#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    pub studios: &'a [Studio],
    pub entry_types: &'a [EntryType],
    pub entries: &'a [CalendarEntry],
    /// All customers and bookings, found by id.
    pub directory: &'a Directory,
    /// What the customer last checked still has from today on, for the delete dialog.
    pub customer_upcoming: Option<(CustomerId, Upcoming)>,
    pub today: Date,
    /// How many people work and the break, for the entry sheet's staffing warning; `None` until the worker has said.
    pub planning: Option<Planning>,
    /// Now, for the commands that stamp the time (archiving).
    pub now: Timestamp,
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
pub struct Dialogs {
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
    /// The open confirmation to restore a backup (ADR 0024), and the file once it was confirmed, for the app to take.
    restore: Option<restore_confirm::ConfirmRestore>,
    restore_confirmed: Option<std::path::PathBuf>,
    /// Whether the booking sheet open now is for a new booking that no entry asked for: its page opens once it is saved.
    open_saved_booking: bool,
    /// The booking to open next, for the app to take.
    booking_to_open: Option<BookingId>,
    /// How many sheets were opened so far.
    openings: u64,
    /// How many saves were attempted so far, by any sheet: the last one's number is the last attempt's [`SaveId`].
    saves: u64,
}

impl Dialogs {
    /// The worker's answer to the save `save`.
    /// The sheet that waits for it closes on success and shows the failure otherwise; an answer to any other attempt
    /// (an earlier one, or of a sheet that is gone) changes nothing.
    /// Returns the booking that was saved, if it was one.
    pub fn saved(&mut self, save: SaveId, result: Result<SavedId, Failure>) -> Option<Booking> {
        let mut saved = None;
        if pending(self.customer_sheet.as_ref()) == Some(save) {
            let name = self.customer_sheet.as_ref().map(|sheet| sheet.saved_name().to_owned());
            if let (Ok(SavedId::Customer(id)), Some(name)) = (&result, name) {
                self.customer_added(*id, name);
            }
            answer(&mut self.customer_sheet, result);
        } else if pending(self.booking_sheet.as_ref()) == Some(save) {
            if let Ok(SavedId::Booking(id)) = &result {
                saved = self.booking_saved(*id);
            }
            answer(&mut self.booking_sheet, result);
        } else if pending(self.entry_sheet.as_ref()) == Some(save) {
            answer(&mut self.entry_sheet, result);
        }
        saved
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

    /// The booking the sheet just saved as `id`, which the entry sheet gets too, if that asked for the booking sheet.
    fn booking_saved(&mut self, id: BookingId) -> Option<Booking> {
        let (booking, customer) = self.booking_sheet.as_ref()?.saved_as(id)?;
        if self.open_saved_booking {
            self.booking_to_open = Some(id);
        }
        if let (true, Some(sheet)) = (self.booking_for_entry, &mut self.entry_sheet) {
            sheet.booking_added(booking.clone(), customer);
        }
        Some(booking)
    }

    /// The id of a save that no sheet makes: no sheet's attempt has it.
    pub fn next_save(&mut self) -> SaveId {
        next_save(&mut self.saves)
    }

    /// The saves that wait for their answers: at most one per open sheet.
    pub fn pending_saves(&self) -> impl Iterator<Item = SaveId> {
        [
            pending(self.entry_sheet.as_ref()),
            pending(self.booking_sheet.as_ref()),
            pending(self.customer_sheet.as_ref()),
        ]
        .into_iter()
        .flatten()
    }

    /// The booking to open since the last call: the one the user asked for in an entry's sheet (which is closed), or a new one
    /// that was saved from the Bookings page or a customer's page.
    pub fn take_booking_to_open(&mut self) -> Option<BookingId> {
        self.booking_to_open.take()
    }

    /// Asks whether to restore the backup file `path`, which the dialog names with `label` ("Sicherung vom …").
    pub fn open_restore(&mut self, path: std::path::PathBuf, label: String) {
        self.restore = Some(restore_confirm::ConfirmRestore::new(path, label));
    }

    /// The file whose restore the user confirmed since the last call.
    pub fn take_restore_confirmed(&mut self) -> Option<std::path::PathBuf> {
        self.restore_confirmed.take()
    }

    /// Opens a customer sheet whose save, sent at `now`, waits for its answer, and returns the attempt: a second sheet
    /// that waits, for tests of several pending saves.
    #[cfg(any(test, feature = "test-support"))]
    pub fn open_waiting_customer(&mut self, now: f64) -> SaveId {
        self.open_new_customer();
        let save = next_save(&mut self.saves);
        if let Some(sheet) = &mut self.customer_sheet {
            sheet.saving_mut().start(save, now);
        }
        save
    }

    /// Why the customer sheet's last save failed; `None` while it waits or once it is closed.
    #[cfg(any(test, feature = "test-support"))]
    pub fn customer_sheet_failure(&self) -> Option<&Failure> {
        self.customer_sheet.as_ref().and_then(|sheet| sheet.saving().failure())
    }

    /// The day the open entry sheet is on, joined with its kept time if it has one (that may run over midnight): the app
    /// watches its entries (and a break around them) for the overlap and the staffing warning.
    pub fn sheet_day(&self) -> Option<TimeRange> {
        self.entry_sheet.as_ref().map(entry_sheet::EntrySheet::watched_range)
    }

    /// The worker could not say what a customer still has: the open delete dialog stops waiting for the answer.
    pub fn check_failed(&mut self) {
        if let Some(confirm) = &mut self.confirm {
            confirm.check_failed();
        }
    }

    /// Whether any sheet or dialog is open: the keyboard belongs to it.
    pub fn is_open(&self) -> bool {
        self.sheet.is_some()
            || self.type_sheet.is_some()
            || self.entry_sheet.is_some()
            || self.booking_sheet.is_some()
            || self.customer_sheet.is_some()
            || self.confirm.is_some()
            || self.restore.is_some()
    }

    /// Whether `show` will send a dialog's question to the worker (the target's entry count, a customer's upcoming
    /// items): the app's last answers are older ones, which the dialog must not show.
    pub fn asking(&self) -> bool {
        self.confirm.as_ref().is_some_and(confirm::ConfirmDelete::asks)
    }

    /// Whether a dialog waits for the worker to check a customer; `upcoming` is the app's last answer.
    pub fn waits_for_check(&self, upcoming: Option<(CustomerId, Upcoming)>) -> bool {
        self.confirm.as_ref().is_some_and(|confirm| confirm.waits(upcoming))
    }

    /// Draws whatever is open and hands the commands the user confirmed to `send`. `entry_count` is the app's last
    /// entry count, `known` what it last confirmed.
    pub fn show(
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
                send(StoreCommand::SaveEntry {
                    save,
                    editing,
                    entry,
                    today: known.today,
                });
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
        self.show_restore(ctx);
    }

    /// Draws the restore confirmation, if open: above everything else.
    fn show_restore(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &mut self.restore else {
            return;
        };
        match confirm.show(ctx) {
            restore_confirm::RestoreStep::Open => {}
            restore_confirm::RestoreStep::Cancelled => self.restore = None,
            restore_confirm::RestoreStep::Confirmed(path) => {
                self.restore = None;
                self.restore_confirmed = Some(path);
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
            send(StoreCommand::SaveBooking {
                save,
                editing,
                booking,
                today: known.today,
            });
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
        && ctx.input(|input| oh3_ui::widgets::keys::first_press(input, egui::Key::Escape))
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}
