//! The sheet's fields: which have errors of their own, and the ids that tell them apart.

use egui::Id;

/// A field of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Name,
    Email,
    Phone,
    Notes,
}

/// The ids of the sheet's fields: they tell the focus where Enter saves, and the sheet's undo histories apart from
/// those of other openings.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ids {
    pub(super) name: Id,
    pub(super) email: Id,
    pub(super) phone: Id,
    pub(super) notes: Id,
}

impl Ids {
    pub(super) fn new(opening: u64) -> Self {
        Self {
            name: Id::unique(("customer_name", opening)),
            email: Id::unique(("customer_email", opening)),
            phone: Id::unique(("customer_phone", opening)),
            notes: Id::unique(("customer_notes", opening)),
        }
    }
}
