//! What the scenarios share: rows built through the core's own checks and stored through the public API.

use jiff::Span;
use jiff::civil::Date;
use oh3_core::{
    BookingDraft, BookingId, BookingStatus, CustomerDetails, CustomerId, EntryDraft, EntryId, EntryLink, EntryType,
    EntryTypeId, Quarter, RawCustomer, StudioColor, StudioId, StudioName,
};
use oh3_storage::{Database, StorageError};

use crate::Failure;

// map_err passes the error by value.
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn storage(err: StorageError) -> Failure {
    Failure::Storage(err.to_string())
}

fn invalid(what: &str, errors: impl std::fmt::Debug) -> Failure {
    Failure::Storage(format!("the seed built {what} the app would refuse: {errors:?}"))
}

/// A customer's texts, as a form would hold them.
pub(crate) struct Person<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub notes: &'a str,
}

/// A booking's values apart from its customer and day.
pub(crate) struct Reservation<'a> {
    pub status: BookingStatus,
    pub paid: bool,
    pub title: &'a str,
    pub note: &'a str,
    pub people: &'a str,
}

impl Reservation<'_> {
    /// Confirmed, unpaid, without texts.
    pub(crate) fn plain() -> Reservation<'static> {
        Reservation {
            status: BookingStatus::Confirmed,
            paid: false,
            title: "",
            note: "",
            people: "",
        }
    }
}

/// An entry on a day, between two wall-clock times (hour, minute) on the quarter-hour grid.
pub(crate) struct Slot<'a> {
    pub studio: StudioId,
    pub kind: Option<EntryTypeId>,
    pub day: Date,
    pub from: (u8, u8),
    pub to: (u8, u8),
    pub link: EntryLink,
    pub title: &'a str,
    pub note: &'a str,
}

impl Slot<'_> {
    /// A standalone entry of no type and no customer, without texts.
    pub(crate) fn new(studio: StudioId, day: Date, from: (u8, u8), to: (u8, u8)) -> Slot<'static> {
        Slot {
            studio,
            kind: None,
            day,
            from,
            to,
            link: EntryLink::Standalone(None),
            title: "",
            note: "",
        }
    }
}

pub(crate) struct Kit<'a> {
    pub db: &'a Database,
    pub today: Date,
}

impl Kit<'_> {
    /// The day `offset` days from today (negative: before).
    pub(crate) fn day(&self, offset: i32) -> Result<Date, Failure> {
        self.today
            .checked_add(Span::new().days(offset))
            .map_err(|err| Failure::Storage(format!("{offset} days from {}: {err}", self.today)))
    }

    pub(crate) fn studio(&self, name: &str, color: StudioColor) -> Result<StudioId, Failure> {
        let name = StudioName::parse(name).map_err(|err| invalid("a studio name", err))?;
        Ok(self.db.add_studio(&name, color).map_err(storage)?.id)
    }

    pub(crate) fn customer(&self, person: &Person<'_>) -> Result<CustomerId, Failure> {
        let raw = RawCustomer {
            name: person.name.to_owned(),
            email: person.email.to_owned(),
            phone: person.phone.to_owned(),
            notes: person.notes.to_owned(),
        };
        let details = CustomerDetails::parse(&raw).map_err(|err| invalid("a customer", err))?;
        Ok(self.db.add_customer(&details).map_err(storage)?.id)
    }

    pub(crate) fn booking(
        &self,
        customer: CustomerId,
        day: Date,
        reservation: &Reservation<'_>,
    ) -> Result<BookingId, Failure> {
        let mut draft = BookingDraft::on(day);
        draft.customer = Some(customer);
        draft.status = reservation.status;
        draft.paid = reservation.paid;
        reservation.title.clone_into(&mut draft.text.title);
        reservation.note.clone_into(&mut draft.text.note);
        reservation.people.clone_into(&mut draft.text.people);
        let booking = draft.validate().map_err(|err| invalid("a booking", err))?;
        Ok(self.db.add_booking(&booking).map_err(storage)?.id)
    }

    pub(crate) fn entry(&self, slot: &Slot<'_>) -> Result<EntryId, Failure> {
        let quarter = |(hour, minute): (u8, u8)| {
            Quarter::from_hm(hour, minute).ok_or_else(|| invalid("a time", format!("{hour}:{minute}")))
        };
        let mut draft = EntryDraft::new_at(Some(slot.studio), slot.day, quarter(slot.from)?);
        draft.end = quarter(slot.to)?;
        draft.kind = slot.kind;
        draft.link = slot.link;
        slot.title.clone_into(&mut draft.details.title);
        slot.note.clone_into(&mut draft.details.note);
        let entry = draft.validate().map_err(|err| invalid("an entry", err))?;
        Ok(self.db.add_entry(&entry, self.today).map_err(storage)?.id)
    }

    /// The entry types the database has, in the user's order.
    pub(crate) fn types(&self) -> Result<Vec<EntryType>, Failure> {
        let types = self.db.entry_types().map_err(storage)?;
        if types.is_empty() {
            return Err(Failure::Storage("the database has no entry types".to_owned()));
        }
        Ok(types)
    }
}

/// A fresh database with `scenario` planted for `today`, for the scenarios' tests.
#[cfg(test)]
pub(crate) fn planted(scenario: crate::Scenario, today: Date) -> (tempfile::TempDir, Database) {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open_in(dir.path()).unwrap();
    crate::plant(&db, scenario, today).unwrap();
    (dir, db)
}
