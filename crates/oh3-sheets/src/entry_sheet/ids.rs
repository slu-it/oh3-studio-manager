//! The sheet's fields: which have errors of their own, and the ids that tell them apart.

use egui::Id;

/// A field of the sheet that has errors of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Studio,
    Time,
    Title,
    Note,
}

/// The ids of the sheet's fields: they tell the focus where Enter saves, and the sheet's undo histories apart from
/// those of other openings.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ids {
    pub(super) booking: Id,
    pub(super) customer: Id,
    pub(super) title: Id,
    pub(super) title_info: Id,
    pub(super) note: Id,
    pub(super) opening: u64,
}

impl Ids {
    pub(super) fn new(opening: u64) -> Self {
        Self {
            booking: Id::unique(("entry_booking", opening)),
            customer: Id::unique(("entry_customer", opening)),
            title: Id::unique(("entry_title", opening)),
            title_info: Id::unique(("entry_title_info", opening)),
            note: Id::unique(("entry_note", opening)),
            opening,
        }
    }

    pub(super) fn combo(&self, name: &'static str) -> Id {
        Id::unique((name, self.opening))
    }
}
