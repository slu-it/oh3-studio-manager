//! The storage worker: one thread owns the [`Database`], executes the commands for studios, booking types and bookings
//! and sends the lists, the watched bookings and the counts back, so the UI thread never touches SQLite (ADR 0008).

use std::cell::Cell;
use std::io;
use std::sync::mpsc;
use std::thread::JoinHandle;

use oh3_core::{
    Booking, BookingId, BookingType, BookingTypeId, NewBooking, Studio, StudioColor, StudioId, StudioName, TimeRange,
    TypeName,
};
use oh3_storage::{Database, StorageError};

/// One attempt to save a booking from the booking sheet; the worker's answer carries it back, so the sheet knows which
/// attempt was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SaveId(pub(crate) u64);

/// A change the UI asks the worker to make.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreCommand {
    Add(StudioName, StudioColor),
    /// Sets the name and the colour of a studio together.
    Update(StudioId, StudioName, StudioColor),
    Delete(StudioId),
    Reorder(Vec<StudioId>),
    /// A new booking type: its name and whether its bookings are drawn striped.
    AddType(TypeName, bool),
    UpdateType(BookingTypeId, TypeName, bool),
    DeleteType(BookingTypeId),
    ReorderTypes(Vec<BookingTypeId>),
    // Boxed: a `NewBooking` (its details are six strings) would make every command, and the dialogs' enums holding
    // one, over 200 bytes (clippy::large_enum_variant).
    /// The booking sheet's Save: adds a booking, or replaces `editing`; the worker answers with
    /// [`StoreEvent::BookingSaved`] for `save`.
    SaveBooking {
        save: SaveId,
        editing: Option<BookingId>,
        booking: Box<NewBooking>,
    },
    UpdateBooking(BookingId, Box<NewBooking>),
    DeleteBooking(BookingId),
    /// Which bookings the UI shows; the worker answers with them and sends them again after every change.
    Watch(Watch),
    /// Asks how many bookings a studio or type has (for the delete dialogs).
    CountBookings(CountOf),
}

/// The time ranges whose bookings the UI shows: the calendar's visible range and the sheet's day. `None` is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Watch {
    pub(crate) calendar: Option<TimeRange>,
    pub(crate) sheet_day: Option<TimeRange>,
}

/// What [`StoreCommand::CountBookings`] counts the bookings of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum CountOf {
    Studio(StudioId),
    Type(BookingTypeId),
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreEvent {
    /// All studios in the user's order, as the database holds them now.
    Studios(Vec<Studio>),
    /// All booking types in the user's order.
    BookingTypes(Vec<BookingType>),
    /// The bookings meeting either range of that watch, each once, ordered by start then id.
    Bookings(Watch, Vec<Booking>),
    /// The answer to [`StoreCommand::CountBookings`].
    BookingCount(CountOf, u64),
    /// The answer to [`StoreCommand::SaveBooking`], sent before the lists: whether that attempt worked.
    BookingSaved(SaveId, Result<(), Failure>),
    /// A command failed, or reading a list (studios, types, bookings) or a count failed.
    Failed(Failure),
}

/// What kind of work failed, so the UI can word the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureKind {
    /// A list or count could not be read (at start, after a command, or on request), or the worker could not be
    /// started.
    Load,
    /// A command (add, update, delete, reorder of studios, types or bookings) failed.
    Save,
}

/// A failure the worker reports: its kind and the technical text (the `StorageError`'s or the OS error's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) kind: FailureKind,
    pub(crate) detail: String,
}

impl Failure {
    pub(crate) fn new(kind: FailureKind, detail: impl std::fmt::Display) -> Self {
        Self {
            kind,
            detail: detail.to_string(),
        }
    }
}

/// The UI thread's handle on the storage worker.
#[derive(Debug)]
pub(crate) struct Store {
    /// `None` only while dropping: taking it closes the channel, which ends the worker's loop.
    commands: Option<mpsc::Sender<StoreCommand>>,
    events: mpsc::Receiver<StoreEvent>,
    worker: Option<JoinHandle<()>>,
    /// Set once a send failed or the event channel was found disconnected: the worker has ended.
    gone: Cell<bool>,
}

impl Store {
    /// Spawns the worker thread (name "oh3-storage"), which owns `db`. It first sends the current studios and booking
    /// types. After every event it calls `notify` (the app passes `request_repaint`).
    pub(crate) fn start(db: Database, notify: impl Fn() + Send + 'static) -> Store {
        Self::start_with(db, notify, spawn_worker)
    }

    /// [`Store::start`] with the thread spawner as a parameter, so a test can make spawning fail.
    fn start_with(db: Database, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Store {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let worker = match spawn(Box::new(move || run(&db, &command_rx, &event_tx, &notify))) {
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
    pub(crate) fn send(&self, command: StoreCommand) -> bool {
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the app asks it from the next commit on; only tests use it now")
    )]
    pub(crate) fn worker_gone(&self) -> bool {
        self.gone.get()
    }

    /// Drains all events received so far; never blocks. Finding the channel disconnected after them means the worker
    /// ended (a panic drops its end), which [`Store::worker_gone`] then says.
    pub(crate) fn try_events(&self) -> Vec<StoreEvent> {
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
}

#[cfg(test)]
impl Store {
    /// A store without a worker, for view tests: the [`FakeWorker`] holds the other channel ends, so a test pushes
    /// events and reads the commands a view sent.
    pub(crate) fn fake() -> (Store, FakeWorker) {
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
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct FakeWorker {
    commands: mpsc::Receiver<StoreCommand>,
    events: mpsc::Sender<StoreEvent>,
}

#[cfg(test)]
impl FakeWorker {
    /// Sends `event` as the worker would (without a notify: tests run the UI themselves).
    pub(crate) fn emit(&self, event: StoreEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub(crate) fn commands(&self) -> Vec<StoreCommand> {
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

/// The worker's loop: sends the studios and the booking types, then executes commands until the [`Store`] closes the
/// channel. After a changing command it sends everything again (studios, types and the bookings of the last watch);
/// the watch and the counts only read.
fn run(db: &Database, commands: &mpsc::Receiver<StoreCommand>, events: &mpsc::Sender<StoreEvent>, notify: &dyn Fn()) {
    let emit = |event| {
        // The receiver lives in the `Store`, which joins this thread before dropping it, so sending cannot fail.
        let _ = events.send(event);
        notify();
    };
    let load_failed = |err: StorageError| StoreEvent::Failed(Failure::new(FailureKind::Load, err));
    let send_studios = || emit(db.studios().map_or_else(load_failed, StoreEvent::Studios));
    let send_types = || emit(db.booking_types().map_or_else(load_failed, StoreEvent::BookingTypes));
    let send_bookings = |watch: Watch| {
        emit(watched_bookings(db, watch).map_or_else(load_failed, |bookings| StoreEvent::Bookings(watch, bookings)));
    };
    let send_lists = |watch: Watch| {
        send_studios();
        send_types();
        if watch != Watch::default() {
            send_bookings(watch);
        }
    };
    let mut watch = Watch::default();
    send_studios();
    send_types();
    for command in commands {
        match execute(db, command) {
            Executed::Read(Read::Watch(new)) => {
                watch = new;
                send_bookings(watch);
            }
            Executed::Read(Read::Count(of)) => emit(match count(db, of) {
                Ok(n) => StoreEvent::BookingCount(of, n),
                Err(err) => load_failed(err),
            }),
            Executed::Saved(save, result) => {
                emit(StoreEvent::BookingSaved(
                    save,
                    result.map_err(|err| Failure::new(FailureKind::Save, err)),
                ));
                send_lists(watch);
            }
            Executed::Changed(result) => {
                if let Err(err) = result {
                    emit(StoreEvent::Failed(Failure::new(FailureKind::Save, err)));
                }
                send_lists(watch);
            }
        }
    }
}

/// The bookings meeting either range of `watch`, each once, ordered by start then id. An empty watch reads nothing.
fn watched_bookings(db: &Database, watch: Watch) -> Result<Vec<Booking>, StorageError> {
    let mut bookings = Vec::new();
    for range in [watch.calendar, watch.sheet_day].into_iter().flatten() {
        bookings.extend(db.bookings_in(&range)?);
    }
    bookings.sort_by_key(|booking| (booking.time.start(), booking.id));
    bookings.dedup_by_key(|booking| booking.id);
    Ok(bookings)
}

/// How many bookings `of` has.
fn count(db: &Database, of: CountOf) -> Result<u64, StorageError> {
    match of {
        CountOf::Studio(id) => db.booking_count_for_studio(id),
        CountOf::Type(id) => db.booking_count_for_type(id),
    }
}

/// What a command was: a change, done now with its result, or a read the loop answers itself.
enum Executed {
    Changed(Result<(), StorageError>),
    /// A booking save of the sheet: its attempt and result, which the loop answers before the lists.
    Saved(SaveId, Result<(), StorageError>),
    Read(Read),
}

/// A command that changes nothing.
enum Read {
    Watch(Watch),
    Count(CountOf),
}

/// Runs a changing command on the database; hands a read back untouched.
fn execute(db: &Database, command: StoreCommand) -> Executed {
    let result = match command {
        StoreCommand::SaveBooking { save, editing, booking } => {
            let result = match editing {
                Some(id) => db.update_booking(id, &booking),
                None => db.add_booking(&booking).map(drop),
            };
            return Executed::Saved(save, result);
        }
        StoreCommand::Watch(watch) => return Executed::Read(Read::Watch(watch)),
        StoreCommand::CountBookings(of) => return Executed::Read(Read::Count(of)),
        StoreCommand::Add(name, color) => db.add_studio(&name, color).map(drop),
        StoreCommand::Update(id, name, color) => db.update_studio(id, &name, color),
        StoreCommand::Delete(id) => db.delete_studio(id),
        StoreCommand::Reorder(order) => db.reorder_studios(&order),
        StoreCommand::AddType(name, striped) => db.add_booking_type(&name, striped).map(drop),
        StoreCommand::UpdateType(id, name, striped) => db.update_booking_type(id, &name, striped),
        StoreCommand::DeleteType(id) => db.delete_booking_type(id),
        StoreCommand::ReorderTypes(order) => db.reorder_booking_types(&order),
        StoreCommand::UpdateBooking(id, booking) => db.update_booking(id, &booking),
        StoreCommand::DeleteBooking(id) => db.delete_booking(id),
    };
    Executed::Changed(result)
}

#[cfg(test)]
mod booking_tests;
#[cfg(test)]
mod tests;
