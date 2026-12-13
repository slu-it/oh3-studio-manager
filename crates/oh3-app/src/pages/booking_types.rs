//! The booking types tab of the Configuration page.

use oh3_core::{BookingType, BookingTypeId};

use crate::dialogs::Dialogs;

/// Draws the tab; returns the new order of all booking type ids when the user dropped a type in a new place.
pub(crate) fn show(_ui: &mut egui::Ui, _types: &[BookingType], _dialogs: &mut Dialogs) -> Option<Vec<BookingTypeId>> {
    None
}
