//! The worker's side: the loop that owns the [`Database`], executes the commands and sends the lists they changed, the
//! watched entries and the answers to questions (ADR 0008).

use std::collections::HashSet;
use std::sync::mpsc;

use jiff::civil::Date;
use oh3_core::{BookingId, CalendarEntry, CustomerId};
use oh3_storage::{Database, StorageError};

use super::lists::{AT_START, List, Lists, changes};
use super::{CountOf, Failure, FailureKind, PublicCalendarData, SaveId, SavedId, StoreCommand, StoreEvent, Watch};

/// The worker's loop: sends the lists the app starts with, then executes commands until the [`super::Store`] closes the
/// channel. After a command, successful or not, it sends again what that may have changed ([`changes`]).
pub(super) fn run(
    db: &Database,
    commands: &mpsc::Receiver<StoreCommand>,
    events: &mpsc::Sender<StoreEvent>,
    notify: &dyn Fn(),
) {
    let mut worker = Worker {
        db,
        events,
        notify,
        watch: Watch::default(),
    };
    worker.send_lists(AT_START);
    for command in commands {
        worker.handle(command);
    }
}

/// What the loop works with.
struct Worker<'a> {
    db: &'a Database,
    events: &'a mpsc::Sender<StoreEvent>,
    notify: &'a dyn Fn(),
    /// What the UI shows, as it last said.
    watch: Watch,
}

impl Worker<'_> {
    fn emit(&self, event: StoreEvent) {
        // The receiver lives in the `Store`, which joins this thread before dropping it, so sending cannot fail.
        let _ = self.events.send(event);
        (self.notify)();
    }

    /// Sends what was read as `event` makes it, or a load failure in its place.
    fn emit_read<T>(&self, read: Result<T, StorageError>, event: impl FnOnce(T) -> StoreEvent) {
        self.emit(read.map_or_else(|err| StoreEvent::Failed(Failure::new(FailureKind::Load, err)), event));
    }

    /// Executes `command`, answers it and sends the lists it may have changed.
    fn handle(&mut self, command: StoreCommand) {
        let lists = changes(&command);
        match execute(self.db, command) {
            Executed::Read(read) => self.answer(read),
            Executed::Saved(save, result) => {
                self.emit(StoreEvent::Saved(save, result.map_err(|err| Failure::save(&err))));
            }
            Executed::Changed(result) => {
                if let Err(err) = result {
                    self.emit(StoreEvent::Failed(Failure::save(&err)));
                }
            }
        }
        self.send_lists(lists);
    }

    fn answer(&mut self, read: Read) {
        match read {
            Read::Watch(watch) => self.change_watch(watch),
            Read::Count(of) => self.emit_read(count(self.db, of), |n| StoreEvent::EntryCount(of, n)),
            Read::Upcoming(id, today) => {
                self.emit_read(self.db.customer_upcoming(id, today), |upcoming| {
                    StoreEvent::CustomerUpcoming(id, upcoming)
                });
            }
            Read::PublicCalendar(today) => {
                // The failure goes into the answer: no `Failed` besides it.
                let data = public_calendar(self.db, today).map_err(|err| Failure::new(FailureKind::Load, err));
                self.emit(StoreEvent::PublicCalendar(data));
            }
        }
    }

    fn send_lists(&self, lists: Lists) {
        for list in lists {
            match list {
                List::Studios => self.emit_read(self.db.studios(), StoreEvent::Studios),
                List::Types => self.emit_read(self.db.entry_types(), StoreEvent::EntryTypes),
                List::Customers => self.emit_read(self.db.customers(), StoreEvent::Customers),
                List::Bookings => self.emit_read(self.db.bookings(), StoreEvent::Bookings),
                List::Planning => self.emit_read(self.db.planning(), StoreEvent::Planning),
                List::Entries => {
                    if !self.watch.same_ranges(&Watch::default()) {
                        self.send_entries();
                    }
                    self.send_booking_entries();
                    self.send_customer_entries();
                }
            }
        }
    }

    /// Watches `watch` from now on and sends the parts of it that differ from the last one; ranges that became empty are
    /// answered with no entries, a booking or customer no longer watched with nothing.
    fn change_watch(&mut self, watch: Watch) {
        let last = std::mem::replace(&mut self.watch, watch);
        if !watch.same_ranges(&last) {
            self.send_entries();
        }
        if watch.booking != last.booking {
            self.send_booking_entries();
        }
        if watch.customer != last.customer {
            self.send_customer_entries();
        }
    }

    /// Sends the entries of the watch's ranges.
    fn send_entries(&self) {
        let watch = self.watch;
        self.emit_read(watched_entries(self.db, watch), |entries| {
            StoreEvent::Entries(watch, entries)
        });
    }

    /// Sends the entries of the watched booking, whatever its status; nothing without one.
    fn send_booking_entries(&self) {
        if let Some(booking) = self.watch.booking {
            self.emit_read(self.db.entries_of_booking(booking), |entries| {
                StoreEvent::BookingEntries(booking, entries)
            });
        }
    }

    /// Sends the entries of the watched customer (their own and their live bookings'); nothing without one.
    fn send_customer_entries(&self) {
        if let Some(customer) = self.watch.customer {
            self.emit_read(self.db.entries_of_customer(customer), |entries| {
                StoreEvent::CustomerEntries(customer, entries)
            });
        }
    }
}

/// The entries meeting either range of `watch`, each once, ordered by start then id. Without a range reads nothing.
fn watched_entries(db: &Database, watch: Watch) -> Result<Vec<CalendarEntry>, StorageError> {
    let mut entries = Vec::new();
    for range in [watch.calendar, watch.sheet_day].into_iter().flatten() {
        entries.extend(db.entries_in(&range)?);
    }
    entries.sort_by_key(|entry| (entry.time.start(), entry.id));
    entries.dedup_by_key(|entry| entry.id);
    Ok(entries)
}

/// What the public calendars' rule needs for `today` (ADR 0026): the days, the studios in order, the types, the
/// entries meeting the widened range and the status of the bookings they are part of, and the planning.
fn public_calendar(db: &Database, today: Date) -> Result<PublicCalendarData, StorageError> {
    let (first, last) = oh3_core::public_days(today);
    let studios = db.studios()?;
    let types = db.entry_types()?;
    let entries = db.entries_in(&oh3_core::availability_read_range(first, last))?;
    // Only the bookings the entries are part of are kept. `bookings` reads every live booking just for the statuses:
    // that costs what the Bookings list after each change costs, which is fine at one run in three minutes.
    let linked: HashSet<BookingId> = entries.iter().filter_map(|entry| entry.link.booking()).collect();
    let statuses = db
        .bookings()?
        .into_iter()
        .filter(|summary| linked.contains(&summary.booking.id))
        .map(|summary| (summary.booking.id, summary.booking.status))
        .collect();
    Ok(PublicCalendarData {
        first,
        last,
        studios,
        types,
        entries,
        statuses,
        planning: db.planning()?,
    })
}

/// How many entries `of` has.
fn count(db: &Database, of: CountOf) -> Result<u64, StorageError> {
    match of {
        CountOf::Studio(id) => db.entry_count_for_studio(id),
        CountOf::Type(id) => db.entry_count_for_type(id),
    }
}

/// What a command was: a change, done now with its result, or a read the worker answers itself.
enum Executed {
    Changed(Result<(), StorageError>),
    /// A sheet's save: its attempt and the record saved, which is answered before the lists.
    Saved(SaveId, Result<SavedId, StorageError>),
    Read(Read),
}

/// A command that changes nothing.
#[derive(Clone, Copy)]
enum Read {
    Watch(Watch),
    Count(CountOf),
    Upcoming(CustomerId, Date),
    PublicCalendar(Date),
}

/// Runs a changing command on the database; hands a read back untouched.
fn execute(db: &Database, command: StoreCommand) -> Executed {
    let result = match command {
        StoreCommand::SaveEntry {
            save,
            editing,
            entry,
            today,
        } => {
            let saved = match editing {
                Some(id) => db.update_entry(id, &entry, today).map(|()| id),
                None => db.add_entry(&entry, today).map(|entry| entry.id),
            };
            return Executed::Saved(save, saved.map(SavedId::Entry));
        }
        StoreCommand::SaveCustomer {
            save,
            editing,
            customer,
        } => {
            let saved = match editing {
                Some(id) => db.update_customer(id, &customer).map(|()| id),
                None => db.add_customer(&customer).map(|customer| customer.id),
            };
            return Executed::Saved(save, saved.map(SavedId::Customer));
        }
        StoreCommand::SaveBooking {
            save,
            editing,
            booking,
            today,
        } => {
            let saved = match editing {
                Some(id) => db.update_booking(id, &booking, today).map(|()| id),
                None => db.add_booking(&booking).map(|booking| booking.id),
            };
            return Executed::Saved(save, saved.map(SavedId::Booking));
        }
        StoreCommand::Watch(watch) => return Executed::Read(Read::Watch(watch)),
        StoreCommand::CountEntries(of) => return Executed::Read(Read::Count(of)),
        StoreCommand::CheckCustomer(id, today) => return Executed::Read(Read::Upcoming(id, today)),
        StoreCommand::PublicCalendar { today } => return Executed::Read(Read::PublicCalendar(today)),
        StoreCommand::Add(name, color) => db.add_studio(&name, color).map(drop),
        StoreCommand::Update(id, name, color) => db.update_studio(id, &name, color),
        StoreCommand::Delete(id) => db.delete_studio(id),
        StoreCommand::Reorder(order) => db.reorder_studios(&order),
        StoreCommand::AddType(fields) => db.add_entry_type(&fields).map(drop),
        StoreCommand::UpdateType(id, fields) => db.update_entry_type(id, &fields),
        StoreCommand::DeleteType(id) => db.delete_entry_type(id),
        StoreCommand::ReorderTypes(order) => db.reorder_entry_types(&order),
        StoreCommand::SetPeopleWorking(people) => db.set_people_working(people),
        StoreCommand::SetBreakLength(length) => db.set_break_length(length),
        StoreCommand::SetRestDay { day, rest } => db.set_rest_day(day, rest),
        StoreCommand::UpdateEntry(id, entry, today) => db.update_entry(id, &entry, today),
        StoreCommand::DeleteEntry(id) => db.delete_entry(id),
        StoreCommand::LinkEntry(id, booking, today) => db.link_entry(id, booking, today),
        StoreCommand::ArchiveCustomer(id, today, now) => db.archive_customer(id, today, now),
        StoreCommand::ArchiveBooking(id, now) => db.archive_booking(id, now),
    };
    Executed::Changed(result)
}
