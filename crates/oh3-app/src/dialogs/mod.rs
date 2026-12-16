//! The modal sheets that add a studio, a booking type or a booking or edit one, and the dialog that confirms deleting
//! one (ADR 0009, ADR 0013).

mod booking_sheet;
mod buttons;
mod confirm;
#[cfg(test)]
mod confirm_tests;
mod enter;
mod name_field;
mod sheet;
#[cfg(test)]
mod sheet_color_tests;
#[cfg(test)]
mod sheet_layout_tests;
#[cfg(test)]
mod studio_sheet_tests;
#[cfg(test)]
mod tests;
mod type_sheet;
#[cfg(test)]
mod type_sheet_tests;

use self::booking_sheet::SaveRequest;
use jiff::civil::Date;
use oh3_core::{Booking, BookingDraft, BookingType, Studio, TimeRange};

use crate::store::{CountOf, Failure, SaveId, StoreCommand};

/// What the user did with a modal this frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Still open.
    Open,
    /// Closed, with the command to send if there is one.
    Close(Option<StoreCommand>),
}

/// What the app last confirmed, for the sheets to draw from: the studios and booking types in the user's order and the
/// bookings of the current watch (the booking sheet's overlap warning looks for the draft's day in them), and today.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Known<'a> {
    pub(crate) studios: &'a [Studio],
    pub(crate) booking_types: &'a [BookingType],
    pub(crate) bookings: &'a [Booking],
    pub(crate) today: Date,
}

/// Which modals are open. At most one of each; the window draws them above everything else.
#[derive(Debug, Default)]
pub(crate) struct Dialogs {
    sheet: Option<sheet::Sheet>,
    type_sheet: Option<type_sheet::TypeSheet>,
    booking_sheet: Option<booking_sheet::BookingSheet>,
    confirm: Option<confirm::ConfirmDelete>,
    /// What the dialogs opened since the last frame want counted; `show` asks the worker.
    count_requests: Vec<CountOf>,
    /// How many sheets were opened so far.
    openings: u64,
    /// How many booking saves were attempted so far: the last one's number is the last attempt's [`SaveId`].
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

    /// Opens the sheet for a new booking type.
    pub(crate) fn open_new_type(&mut self) {
        self.open_type(type_sheet::Mode::New);
    }

    /// Opens the sheet for editing the booking type `kind`.
    pub(crate) fn open_edit_type(&mut self, kind: &BookingType) {
        self.open_type(type_sheet::Mode::Edit(kind.clone()));
    }

    fn open_type(&mut self, mode: type_sheet::Mode) {
        self.openings += 1;
        self.type_sheet = Some(type_sheet::TypeSheet::new(mode, self.openings));
    }

    /// Opens the sheet for a new booking, filled in as `draft`.
    pub(crate) fn open_new_booking(&mut self, draft: BookingDraft) {
        self.open_booking(None, None, draft);
    }

    /// Opens the sheet to edit `booking`.
    pub(crate) fn open_edit_booking(&mut self, booking: &Booking) {
        self.open_booking(
            Some(booking.id),
            Some(booking.time),
            BookingDraft::from_booking(booking),
        );
    }

    fn open_booking(
        &mut self,
        editing: Option<oh3_core::BookingId>,
        stored: Option<oh3_core::TimeRange>,
        draft: BookingDraft,
    ) {
        self.openings += 1;
        self.booking_sheet = Some(booking_sheet::BookingSheet::new(editing, stored, draft, self.openings));
    }

    /// The worker's answer to the booking save `save`.
    /// The sheet that waits for it closes on success and shows the failure otherwise; an answer to any other attempt
    /// (an earlier one, or of a sheet that is gone) changes nothing.
    pub(crate) fn booking_saved(&mut self, save: SaveId, result: Result<(), Failure>) {
        let Some(sheet) = &mut self.booking_sheet else {
            return;
        };
        if sheet.saving_id() != Some(save) {
            return;
        }
        match result {
            Ok(()) => self.booking_sheet = None,
            Err(failure) => sheet.failed(failure),
        }
    }

    /// The booking save that waits for its answer, if any.
    pub(crate) fn pending_save(&self) -> Option<SaveId> {
        self.booking_sheet
            .as_ref()
            .and_then(booking_sheet::BookingSheet::saving_id)
    }

    /// The day the open booking sheet is on: the app watches its bookings for the overlap warning.
    pub(crate) fn sheet_day(&self) -> Option<TimeRange> {
        self.booking_sheet.as_ref().map(booking_sheet::BookingSheet::day)
    }

    /// Asks whether to delete the booking the open sheet is editing; the dialog names it as the sheet opened with it.
    fn ask_delete_booking(&mut self, request: booking_sheet::DeleteRequest) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Booking {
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

    /// Asks whether to delete the booking type `kind`; the dialog names it as it is now.
    pub(crate) fn ask_delete_type(&mut self, kind: &BookingType) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Type(kind.clone())));
        self.count_requests.push(CountOf::Type(kind.id));
    }

    /// Whether any sheet or dialog is open: the keyboard belongs to it.
    pub(crate) fn is_open(&self) -> bool {
        self.sheet.is_some() || self.type_sheet.is_some() || self.booking_sheet.is_some() || self.confirm.is_some()
    }

    /// Whether a dialog opened since the last frame, so that `show` asks for a count: the app's last count is an older
    /// one, which the dialog must not show.
    pub(crate) fn counting(&self) -> bool {
        !self.count_requests.is_empty()
    }

    /// Draws whatever is open and hands the commands the user confirmed to `send`. `booking_count` is the app's last
    /// booking count, `known` what it last confirmed.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        booking_count: Option<(CountOf, u64)>,
        known: &Known<'_>,
        mut send: impl FnMut(StoreCommand),
    ) {
        for of in self.count_requests.drain(..) {
            send(StoreCommand::CountBookings(of));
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
            && let Step::Close(command) = sheet.show(ctx, known.booking_types)
        {
            self.type_sheet = None;
            if let Some(command) = command {
                send(command);
            }
        }
        if let Some(sheet) = &mut self.booking_sheet {
            let step = sheet.show(ctx, known, self.confirm.is_some());
            let request = sheet.take_delete();
            let save = sheet.take_save();
            if let Step::Close(command) = step {
                self.booking_sheet = None;
                if let Some(command) = command {
                    send(command);
                }
            } else if let Some(SaveRequest { editing, booking }) = save {
                // The sheet stays open and locked until the worker answers this attempt.
                self.saves += 1;
                let save = SaveId(self.saves);
                sheet.start_saving(save, ctx.input(|input| input.time));
                // A dropdown or the month picker is a popup of its own: it would stay usable over the locked sheet.
                egui::Popup::close_all(ctx);
                send(StoreCommand::SaveBooking { save, editing, booking });
            }
            if let Some(request) = request {
                self.ask_delete_booking(request);
            }
        }
        if let Some(confirm) = &mut self.confirm
            && let Step::Close(command) = confirm.show(ctx, counted(booking_count, confirm.of()))
        {
            self.confirm = None;
            if let Some(command) = command {
                // Deleting the booking closes the sheet it was asked from.
                if matches!(command, StoreCommand::DeleteBooking(_)) {
                    self.booking_sheet = None;
                }
                send(command);
            }
        }
    }
}

/// The number of bookings in `count` if it counted `of`; a count of something else is an older one.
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
