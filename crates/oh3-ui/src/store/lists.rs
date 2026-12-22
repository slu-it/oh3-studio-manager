//! Which lists a command may have changed: only these are sent again after it (ADR 0008).

use super::StoreCommand;

/// A list the worker sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum List {
    Studios,
    Types,
    Customers,
    Bookings,
    /// What the watch asks for: the entries of its ranges, if it has any, then those of its booking and of its customer, if
    /// it has them.
    Entries,
    /// The planning settings: the people working, the break and the rest days.
    Planning,
}

/// Lists in the order they are sent.
pub(super) type Lists = &'static [List];

/// What the worker sends when it starts; nothing is watched yet.
pub(super) const AT_START: Lists = &[
    List::Studios,
    List::Types,
    List::Customers,
    List::Bookings,
    List::Planning,
];

/// The lists `command` may have changed, whether it succeeded or not; none for a command that only reads.
pub(super) fn changes(command: &StoreCommand) -> Lists {
    use List::{Bookings, Customers, Entries, Planning, Studios, Types};
    match command {
        StoreCommand::Add(..) | StoreCommand::Update(..) | StoreCommand::Reorder(_) => &[Studios],
        // Deletes the studio's entries, which the bookings' summaries name.
        StoreCommand::Delete(_) => &[Studios, Bookings, Entries],
        StoreCommand::AddType(..) | StoreCommand::UpdateType(..) | StoreCommand::ReorderTypes(_) => &[Types],
        // Takes the type from its entries; a summary does not name it.
        StoreCommand::DeleteType(_) => &[Types, Entries],
        StoreCommand::SaveCustomer { .. } | StoreCommand::ArchiveCustomer(..) => &[Customers],
        StoreCommand::SaveBooking { .. }
        | StoreCommand::ArchiveBooking(..)
        | StoreCommand::SaveEntry { .. }
        | StoreCommand::UpdateEntry(..)
        | StoreCommand::DeleteEntry(_)
        | StoreCommand::LinkEntry(..) => &[Bookings, Entries],
        StoreCommand::SetPeopleWorking(_) | StoreCommand::SetBreakLength(_) | StoreCommand::SetRestDay { .. } => {
            &[Planning]
        }
        StoreCommand::Watch(_)
        | StoreCommand::CountEntries(_)
        | StoreCommand::CheckCustomer(..)
        | StoreCommand::PublicCalendar { .. } => &[],
    }
}

#[cfg(test)]
mod tests;
