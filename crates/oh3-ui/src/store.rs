//! The app's side of the storage worker: the commands it takes, the events it answers with and the [`Store`] that
//! holds both channels. One thread owns the [`Database`] (`worker.rs`), so the UI thread never touches SQLite
//! (ADR 0008).

mod lists;
mod worker;

use std::cell::Cell;
use std::collections::HashMap;
use std::io;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Instant;

use jiff::Timestamp;
use jiff::civil::{Date, Weekday};
use oh3_core::{
    BookingId, BookingStatus, BookingSummary, BreakLength, CalendarEntry, Customer, CustomerDetails, CustomerId,
    EntryId, EntryType, EntryTypeId, NewBooking, NewEntry, PeopleWorking, Planning, Studio, StudioColor, StudioId,
    StudioName, TimeRange, TypeFields,
};
use oh3_storage::{Database, StorageError, Upcoming};

/// One attempt to save from a sheet; the worker's answer carries it back, so the sheet knows which attempt was
/// answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SaveId(pub u64);

/// A change the UI asks the worker to make.
#[derive(Debug, Clone, PartialEq)]
pub enum StoreCommand {
    Add(StudioName, StudioColor),
    /// Sets the name and the colour of a studio together.
    Update(StudioId, StudioName, StudioColor),
    Delete(StudioId),
    Reorder(Vec<StudioId>),
    /// A new entry type: its name, the pattern its entries are drawn with and whether they need a person.
    AddType(TypeFields),
    /// Sets the name, the pattern and the flag of an entry type together.
    UpdateType(EntryTypeId, TypeFields),
    DeleteType(EntryTypeId),
    ReorderTypes(Vec<EntryTypeId>),
    /// Stores the number of people working (ADR 0018).
    SetPeopleWorking(PeopleWorking),
    /// Stores the break after an entry (ADR 0018, configurable break).
    SetBreakLength(BreakLength),
    /// Makes one weekday a rest day, or a working day again (ADR 0028). It names one day, never the whole set, so that
    /// quick clicks or a second app instance cannot undo each other's change.
    SetRestDay {
        day: Weekday,
        rest: bool,
    },
    // The records to save are boxed (`NewEntry`, `CustomerDetails`, `NewBooking`): inline, the largest of them would
    // set the size of every command, and of the dialogs' enums holding one.
    // Writes that could give a deleted customer something upcoming carry today, the Berlin date, for that rule
    // (ADR 0014). It comes from the app's clock; the worker reads none.
    /// The entry sheet's Save: adds an entry, or replaces `editing`; the worker answers with [`StoreEvent::Saved`] for
    /// `save`.
    SaveEntry {
        save: SaveId,
        editing: Option<EntryId>,
        entry: Box<NewEntry>,
        today: Date,
    },
    UpdateEntry(EntryId, Box<NewEntry>, Date),
    DeleteEntry(EntryId),
    /// Makes a standalone entry part of a booking.
    LinkEntry(EntryId, BookingId, Date),
    /// A customer sheet's Save: adds a customer, or replaces `editing`; answered as [`StoreCommand::SaveEntry`].
    SaveCustomer {
        save: SaveId,
        editing: Option<CustomerId>,
        customer: Box<CustomerDetails>,
    },
    /// Archives a customer. Today (the Berlin date) and now come from the app's clock; the worker reads none.
    ArchiveCustomer(CustomerId, Date, Timestamp),
    /// A booking sheet's Save: adds a booking, or replaces `editing`; answered as [`StoreCommand::SaveEntry`].
    SaveBooking {
        save: SaveId,
        editing: Option<BookingId>,
        booking: Box<NewBooking>,
        today: Date,
    },
    /// Archives a booking as of now, by the app's clock.
    ArchiveBooking(BookingId, Timestamp),
    /// Which entries the UI shows; the worker answers with the parts that changed and sends them again after every
    /// command that may have changed them.
    Watch(Watch),
    /// Asks how many entries a studio or type has (for the delete dialogs).
    CountEntries(CountOf),
    /// Asks what a customer still has from today (the Berlin date) on (for the delete dialog).
    CheckCustomer(CustomerId, Date),
    /// Asks for what the public calendars' rule needs (ADR 0026), answered with [`StoreEvent::PublicCalendar`] and no
    /// list. `today` is the Berlin date, from the caller's clock; the worker reads none.
    PublicCalendar {
        today: Date,
    },
}

impl StoreCommand {
    /// The save of a sheet or of a picked status this is, if it is one: [`StoreEvent::Saved`] answers it.
    pub fn save(&self) -> Option<SaveId> {
        match self {
            StoreCommand::SaveEntry { save, .. }
            | StoreCommand::SaveCustomer { save, .. }
            | StoreCommand::SaveBooking { save, .. } => Some(*save),
            _ => None,
        }
    }

    /// Whether it changes something, else it only reads.
    pub fn changes(&self) -> bool {
        !lists::changes(self).is_empty()
    }
}

/// The entries the UI shows: those of two time ranges, the calendar's visible one and the sheet's day, those of the
/// booking whose page is open and those of the customer whose page is open (their own and their live bookings'). `None`
/// is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Watch {
    pub calendar: Option<TimeRange>,
    pub sheet_day: Option<TimeRange>,
    pub booking: Option<BookingId>,
    pub customer: Option<CustomerId>,
}

impl Watch {
    /// Whether both watches name the same time ranges, so that the same [`StoreEvent::Entries`] answer them, whatever
    /// their bookings.
    pub fn same_ranges(&self, other: &Watch) -> bool {
        (self.calendar, self.sheet_day) == (other.calendar, other.sheet_day)
    }
}

/// What [`StoreCommand::CountEntries`] counts the entries of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountOf {
    Studio(StudioId),
    Type(EntryTypeId),
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq)]
pub enum StoreEvent {
    /// All studios in the user's order, as the database holds them now.
    Studios(Vec<Studio>),
    /// All entry types in the user's order.
    EntryTypes(Vec<EntryType>),
    /// All customers, the archived ones included and flagged: past bookings and entries name them.
    Customers(Vec<Customer>),
    /// All bookings that are not archived, with a summary of their entries.
    Bookings(Vec<BookingSummary>),
    /// The planning settings, as stored: the number of people working, the break after an entry and the rest days.
    Planning(Planning),
    /// The entries meeting either range of that watch, each once, ordered by start then id.
    Entries(Watch, Vec<CalendarEntry>),
    /// The entries of the watched booking, whatever its status. Apart from `Entries`, so that those of a cancelled
    /// booking never reach a calendar.
    BookingEntries(BookingId, Vec<CalendarEntry>),
    /// The entries of the watched customer, their own and those of their bookings that are neither cancelled nor
    /// archived, by start then id. Apart from `Entries`, which holds the watched ranges only.
    CustomerEntries(CustomerId, Vec<CalendarEntry>),
    /// The answer to [`StoreCommand::CountEntries`].
    EntryCount(CountOf, u64),
    /// The answer to [`StoreCommand::CheckCustomer`].
    CustomerUpcoming(CustomerId, Upcoming),
    /// The answer to [`StoreCommand::PublicCalendar`]: the data, or a [`FailureKind::Load`] failure when any of its reads
    /// failed (never also a [`StoreEvent::Failed`]).
    PublicCalendar(Result<PublicCalendarData, Failure>),
    /// The answer to a sheet's save, sent before the lists: the record saved, or why that attempt failed.
    Saved(SaveId, Result<SavedId, Failure>),
    /// A command other than a sheet's save failed, or reading a list, a count or a customer's upcoming items failed.
    Failed(Failure),
}

/// What the public calendars' rule needs (ADR 0026), read at one time by the storage worker.
#[derive(Debug, Clone, PartialEq)]
pub struct PublicCalendarData {
    /// The first day shown, and the last (`oh3_core::public_days`), both inclusive.
    pub first: Date,
    pub last: Date,
    /// The studios in the user's order, with their names (the public calendars show them).
    pub studios: Vec<Studio>,
    /// All entry types.
    pub types: Vec<EntryType>,
    /// The entries meeting `oh3_core::availability_read_range(first, last)`; those of archived and cancelled bookings
    /// are not among them (as `Database::entries_in` gives).
    pub entries: Vec<CalendarEntry>,
    /// The status of every booking those entries are part of.
    pub statuses: HashMap<BookingId, BookingStatus>,
    /// The planning settings, as stored.
    pub planning: Planning,
}

/// The record a sheet's save added or changed, so that a sheet opened from another can be answered with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedId {
    Entry(EntryId),
    Customer(CustomerId),
    Booking(BookingId),
}

/// What kind of work failed, so the UI can word the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// A list, a count or a customer's upcoming items could not be read (at start, after a command, or on request), or
    /// the worker could not be started.
    Load,
    /// A command that changes something failed.
    Save,
    /// A backup failed (ADR 0024); the detail is the backup thread's technical text.
    Backup,
    /// A restore failed or was refused (ADR 0024); the detail is the backup thread's technical text.
    Restore,
    /// The public calendars could not be read or written (ADR 0026); the detail is the website thread's technical text.
    Website,
    /// The website files could not be uploaded (ADR 0027); the detail is the upload error's text.
    WebsiteUpload,
}

/// A failure the worker reports: its kind and the technical text (the `StorageError`'s or the OS error's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    pub detail: String,
    /// The deleted customer the change would have given something upcoming (ADR 0014), if that is why it failed: the user
    /// gets there by an ordinary action, so the banner says it in their language.
    pub(crate) deleted_customer: Option<CustomerId>,
}

impl Failure {
    pub fn new(kind: FailureKind, detail: impl std::fmt::Display) -> Self {
        Self {
            kind,
            detail: detail.to_string(),
            deleted_customer: None,
        }
    }

    /// The failure of a change that storage refused or could not make.
    pub fn save(error: &StorageError) -> Self {
        let deleted_customer = match error {
            StorageError::UpcomingForDeletedCustomer { id } => Some(*id),
            _ => None,
        };
        Self {
            deleted_customer,
            ..Self::new(FailureKind::Save, error)
        }
    }
}

/// The UI thread's handle on the storage worker.
#[derive(Debug)]
pub struct Store {
    /// `None` only while dropping: taking it closes the channel, which ends the worker's loop.
    commands: Option<mpsc::Sender<StoreCommand>>,
    events: mpsc::Receiver<StoreEvent>,
    worker: Option<JoinHandle<()>>,
    /// Set once a send failed or the event channel was found disconnected: the worker has ended.
    gone: Cell<bool>,
}

impl Store {
    /// Spawns the worker thread (name "oh3-storage"), which owns `db`. It first sends the current studios, entry types,
    /// customers, bookings and the planning settings. After every event it calls `notify` (the app passes
    /// `request_repaint`).
    pub fn start(db: Database, notify: impl Fn() + Send + 'static) -> Store {
        Self::start_with(db, notify, spawn_worker)
    }

    /// [`Store::start`] with the thread spawner as a parameter, so a test can make spawning fail.
    fn start_with(db: Database, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Store {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let worker = match spawn(Box::new(move || worker::run(&db, &command_rx, &event_tx, &notify))) {
            Ok(worker) => Some(worker),
            Err(err) => {
                tracing::error!(%err, "cannot start the storage worker");
                // The receiver is in the store built below, so sending cannot fail. The first frame shows it as a
                // load failure; the command channel is closed, so `send` logs every command it drops.
                let _ = failure.send(StoreEvent::Failed(Failure::new(FailureKind::Load, err)));
                None
            }
        };
        Store {
            commands: Some(commands),
            events,
            worker,
            gone: Cell::new(false),
        }
    }

    /// Queues a command; never blocks. Returns whether it was queued: if the worker is gone (it panicked or never
    /// started), logs and drops it.
    pub fn send(&self, command: StoreCommand) -> bool {
        if let Some(commands) = &self.commands
            && let Err(mpsc::SendError(command)) = commands.send(command)
        {
            tracing::error!(?command, "the storage worker is gone; command dropped");
            self.gone.set(true);
            return false;
        }
        true
    }

    /// Whether the worker is known to be gone: a command could not be queued, or `try_events` found the event channel
    /// disconnected (after the events it had left) because the worker ended. Never blocks. A worker that stopped is
    /// seen by the next call of either.
    pub fn worker_gone(&self) -> bool {
        self.gone.get()
    }

    /// Drains all events received so far; never blocks. Finding the channel disconnected after them means the worker
    /// ended (a panic drops its end), which [`Store::worker_gone`] then says.
    pub fn try_events(&self) -> Vec<StoreEvent> {
        let mut events = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => events.push(event),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.gone.set(true);
                    break;
                }
            }
        }
        events
    }

    /// Waits until `deadline` for the answer to a [`StoreCommand::PublicCalendar`], dropping the events that come
    /// before it: for the website's exit only, when no frame takes in the events any more (ADR 0027, "At exit").
    /// `None` when none came in time or the worker is gone. Blocks.
    pub fn wait_public_calendar(&self, deadline: Instant) -> Option<Result<PublicCalendarData, Failure>> {
        loop {
            match self
                .events
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(StoreEvent::PublicCalendar(answer)) => return Some(answer),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Store {
    /// A store without a worker, for view tests: the [`FakeWorker`] holds the other channel ends, so a test pushes
    /// events and reads the commands a view sent.
    pub fn fake() -> (Store, FakeWorker) {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let store = Store {
            commands: Some(commands),
            events,
            worker: None,
            gone: Cell::new(false),
        };
        (
            store,
            FakeWorker {
                commands: command_rx,
                events: event_tx,
            },
        )
    }
}

/// The worker's side of a [`Store::fake`].
// Behaves like the worker on the channel level because it holds the very channel ends `start` hands the worker (same
// `mpsc::channel` calls, same `Store` fields): events reach `try_events`, commands sent with `send` arrive in order.
// Checked by `fake_events_arrive_via_try_events` and `fake_sees_the_commands_sent`, which use the same `Store` calls as
// the worker tests.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug)]
pub struct FakeWorker {
    commands: mpsc::Receiver<StoreCommand>,
    events: mpsc::Sender<StoreEvent>,
}

#[cfg(any(test, feature = "test-support"))]
impl FakeWorker {
    /// Sends `event` as the worker would (without a notify: tests run the UI themselves).
    // A test hook: a panic fails the test, as `unwrap` in `#[cfg(test)]` code, which clippy does not see in this cfg.
    #[allow(clippy::unwrap_used, clippy::missing_panics_doc)]
    pub fn emit(&self, event: StoreEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub fn commands(&self) -> Vec<StoreCommand> {
        self.commands.try_iter().collect()
    }
}

/// Closes the command channel, so the worker ends after the commands already queued, and waits for it: a running write
/// finishes before the app exits.
impl Drop for Store {
    fn drop(&mut self) {
        drop(self.commands.take());
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            tracing::error!("the storage worker panicked");
        }
    }
}

/// Starts a thread that runs the given work.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>>;

/// The real [`Spawn`]: a thread named "oh3-storage".
fn spawn_worker(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-storage".to_owned()).spawn(work)
}

#[cfg(test)]
mod booking_tests;
#[cfg(test)]
mod customer_entries_tests;
#[cfg(test)]
mod customer_tests;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod planning_tests;
#[cfg(test)]
mod public_calendar_tests;
#[cfg(test)]
mod tests;
