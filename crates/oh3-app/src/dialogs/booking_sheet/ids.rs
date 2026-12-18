//! The sheet's fields: which have errors of their own, and the ids that tell them apart.

use egui::Id;

/// A field of the sheet that has errors of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Customer,
    People,
    Title,
    Note,
}

/// The ids of the sheet's fields: they tell the focus where Enter saves, and the sheet's undo histories apart from
/// those of other openings.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ids {
    pub(super) customer: Id,
    pub(super) status: Id,
    pub(super) paid: Id,
    pub(super) people: Id,
    pub(super) title: Id,
    pub(super) title_info: Id,
    pub(super) note: Id,
}

impl Ids {
    pub(super) fn new(opening: u64) -> Self {
        Self {
            customer: Id::unique(("booking_customer", opening)),
            status: Id::unique(("booking_status", opening)),
            paid: Id::unique(("booking_paid", opening)),
            people: Id::unique(("booking_people", opening)),
            title: Id::unique(("booking_title", opening)),
            title_info: Id::unique(("booking_title_info", opening)),
            note: Id::unique(("booking_note", opening)),
        }
    }
}
