//! Opening the sheets and the delete dialog.

use jiff::civil::Date;
use oh3_core::{
    Booking, BookingDraft, BookingStatus, BookingSummary, CalendarEntry, Customer, CustomerId, EntryDraft, EntryId,
    EntryType, Studio, TimeRange,
};

use super::{Asking, Dialogs, booking_sheet, confirm, customer_sheet, entry_sheet, sheet, type_sheet};
use crate::app::directory::Directory;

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

    fn open_entry(&mut self, editing: Option<EntryId>, stored: Option<TimeRange>, draft: EntryDraft) {
        self.openings += 1;
        self.entry_sheet = Some(entry_sheet::EntrySheet::new(editing, stored, draft, self.openings));
    }

    /// Opens the sheet for a new booking on `today`, for nobody yet.
    pub(crate) fn open_new_booking(&mut self, today: Date) {
        self.open_new_booking_as(BookingDraft::on(today));
    }

    /// Opens the sheet for a new booking on `today` for `customer`.
    pub(crate) fn open_new_booking_for(&mut self, today: Date, customer: CustomerId) {
        self.open_new_booking_as(BookingDraft {
            customer: Some(customer),
            ..BookingDraft::on(today)
        });
    }

    fn open_new_booking_as(&mut self, draft: BookingDraft) {
        self.openings += 1;
        self.booking_for_entry = false;
        self.booking_sheet = Some(booking_sheet::BookingSheet::add(draft, self.openings));
    }

    /// Opens the sheet for a new booking above the entry sheet, which asks for it and gets it.
    pub(super) fn add_booking(&mut self, preset: booking_sheet::Preset) {
        self.openings += 1;
        self.booking_for_entry = true;
        self.booking_sheet = Some(booking_sheet::BookingSheet::add_for_entry(preset, self.openings));
    }

    /// Opens the sheet to edit the booking in `summary`; `today` and the customers in `directory` tell whether it may keep
    /// a customer who was deleted.
    pub(crate) fn open_edit_booking(&mut self, summary: &BookingSummary, today: Date, directory: &Directory) {
        let booking = &summary.booking;
        let tolerated = live_with_deleted_customer(booking, booking.status, today, directory);
        self.openings += 1;
        self.booking_for_entry = false;
        self.booking_sheet = Some(booking_sheet::BookingSheet::edit(booking, tolerated, self.openings));
    }

    /// Opens the sheet of the booking in `summary` with `status` picked, if the sheet would refuse that status: it shows why.
    /// Returns whether it would; else the status can be saved as it is.
    pub(crate) fn open_refused_status(
        &mut self,
        summary: &BookingSummary,
        status: BookingStatus,
        today: Date,
        directory: &Directory,
    ) -> bool {
        let booking = &summary.booking;
        let live = |status| live_with_deleted_customer(booking, status, today, directory);
        if live(booking.status) || !live(status) {
            return false;
        }
        self.open_edit_booking(summary, today, directory);
        if let Some(sheet) = &mut self.booking_sheet {
            sheet.pick_status(status);
        }
        true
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
    pub(super) fn add_customer(&mut self, name: String, asking: Option<Asking>) {
        self.openings += 1;
        self.customer_for = asking;
        self.customer_sheet = Some(customer_sheet::CustomerSheet::add(name, self.openings));
    }

    /// Asks whether to delete the entry the open sheet is editing; the dialog names it as the sheet opened with it.
    pub(super) fn ask_delete_entry(&mut self, request: entry_sheet::DeleteRequest) {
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

    pub(super) fn ask_delete_booking_named(&mut self, request: booking_sheet::DeleteRequest) {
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

    pub(super) fn ask_delete_customer_named(&mut self, id: CustomerId, name: String) {
        self.confirm = Some(confirm::ConfirmDelete::new(confirm::Target::Customer { id, name }));
    }
}

/// Whether `booking` with `status` would be active and upcoming for a deleted customer
/// ([`booking_sheet::live_with_deleted_customer`]).
fn live_with_deleted_customer(booking: &Booking, status: BookingStatus, today: Date, directory: &Directory) -> bool {
    let customer = directory.customer(booking.customer);
    let deleted = customer.is_some_and(|customer| customer.archived);
    booking_sheet::live_with_deleted_customer(deleted, status, booking.day, today)
}
