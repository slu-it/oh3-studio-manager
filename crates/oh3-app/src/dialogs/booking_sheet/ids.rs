//! The sheet's fields: which have errors of their own, and the ids that tell them apart.

use egui::Id;
use oh3_core::{DetailErrors, FieldError, RawDetails};

/// A field of the sheet that has errors of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Studio,
    Time,
    Title,
    CustomerName,
    Phone,
    Email,
    People,
    Note,
}

/// A single-line text field of the details: the ones Enter saves from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Title,
    CustomerName,
    Phone,
    Email,
    People,
}

impl Line {
    /// The text of this field in `raw`.
    pub(super) fn text(self, raw: &mut RawDetails) -> &mut String {
        match self {
            Self::Title => &mut raw.title,
            Self::CustomerName => &mut raw.customer_name,
            Self::Phone => &mut raw.customer_phone,
            Self::Email => &mut raw.customer_email,
            Self::People => &mut raw.people,
        }
    }

    /// The field it is, for its errors.
    pub(super) fn field(self) -> Field {
        match self {
            Self::Title => Field::Title,
            Self::CustomerName => Field::CustomerName,
            Self::Phone => Field::Phone,
            Self::Email => Field::Email,
            Self::People => Field::People,
        }
    }
}

impl Field {
    /// What is wrong with this details field.
    pub(super) fn error(self, errors: &DetailErrors) -> Option<FieldError> {
        match self {
            Self::Title => errors.title,
            Self::CustomerName => errors.customer_name,
            Self::Phone => errors.customer_phone,
            Self::Email => errors.customer_email,
            Self::People => errors.people,
            Self::Note => errors.note,
            Self::Studio | Self::Time => None,
        }
    }
}

/// The ids of the sheet's fields: they tell the focus where Enter saves, and the sheet's undo histories apart from
/// those of other openings.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ids {
    pub(super) title: Id,
    pub(super) name: Id,
    pub(super) phone: Id,
    pub(super) email: Id,
    pub(super) people: Id,
    pub(super) note: Id,
    pub(super) opening: u64,
}

impl Ids {
    pub(super) fn new(opening: u64) -> Self {
        Self {
            title: Id::unique(("booking_title", opening)),
            name: Id::unique(("booking_customer_name", opening)),
            phone: Id::unique(("booking_phone", opening)),
            email: Id::unique(("booking_email", opening)),
            people: Id::unique(("booking_people", opening)),
            note: Id::unique(("booking_note", opening)),
            opening,
        }
    }

    /// The single-line fields: Enter in one of them saves.
    pub(super) fn enter_fields(&self) -> [Id; 5] {
        [self.title, self.name, self.phone, self.email, self.people]
    }

    pub(super) fn combo(&self, name: &'static str) -> Id {
        Id::unique((name, self.opening))
    }
}
