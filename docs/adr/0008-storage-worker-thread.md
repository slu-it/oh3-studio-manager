# 0008. Storage worker thread: one thread owns the database, the UI holds the last confirmed list

- **Status:** Accepted; amended 2026-12-13 (bookings); amended 2026-12-16 (the booking sheet waits for the save);
  amended 2026-12-16 (customers and bookings: each command names its lists; a save without a sheet);
  amended 2026-12-17 (the watched customer); amended 2026-12-18 (people working); amended 2026-12-18 (a new
  booking the list lacks is added without entries); amended 2026-12-19 (planning: people working and break);
  amended 2026-12-19 (backups; 2026-12-20 the restore); amended 2026-12-22 (planning: rest days)
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`); only the last amendment
  means the bookings of ADR 0014.
- **Date:** 2026-12-13

## Context

The UI conventions forbid blocking I/O in `ui()`. Every SQLite statement is blocking I/O, and with the 5 s busy
timeout (ADR 0003) one write that waits for another connection's lock would freeze the window for up to 5 s.
`rusqlite::Connection`, and so `Database`, is `Send` but not `Sync`: one thread at a time may use it.

## Decision

- One worker thread, named `oh3-storage`, owns the `Database` once startup has opened it
  (`crates/oh3-ui/src/store.rs`, its loop in `store/worker.rs`). The UI thread holds a `Store`: it sends
  `StoreCommand`s (add, update (name and colour), delete, reorder studios) and drains `StoreEvent`s once per frame,
  never blocking (`std::sync::mpsc`).
- The worker sends the full studio list (`StoreEvent::Studios`) when it starts and after every command that may have
  changed it, read back from the database (the other lists and which command sends which: the last amendment). A
  failing command first sends `StoreEvent::Failed` of kind `Save` (the `StorageError`'s technical text), then the list
  as the database now holds it. If reading the list fails (at start or after a command), a `Failed` of kind `Load` is
  sent instead of the list (so a command and a read that both fail send a `Save` and a `Load` failure and no list).
  The kind decides the banner's wording: "could not be saved" or "could not be loaded".
- After every event the worker calls a `notify` callback; the app passes `egui::Context::request_repaint`, so the UI
  wakes up without polling.
- The worker ends when the `Store` is dropped: dropping closes the command channel, the worker finishes the commands
  already queued, and `Drop` joins it. A write that is running when the app exits is finished, never cut off. This
  relies on eframe 0.38 dropping the `App` on the main thread in `save_and_destroy` (`WgpuWinitApp` takes and drops
  its running state there, before `std::process::exit`); check it again on every eframe upgrade. A panicked worker is
  logged, never re-raised in `Drop`.
- If the worker thread cannot be spawned, the store sends `StoreEvent::Failed` of kind `Load` with the OS error at
  once, so the UI reports that the data could not be loaded instead of silently showing an empty list; commands
  are then logged and dropped.
- The UI shows the last list the worker confirmed, with two exceptions, both shown optimistically: a new order, and an
  edited booking (see the amendment on bookings below). After a drop on the Studios page the app re-sorts its list into the new order at once and sends `Reorder`; the worker's next
  list replaces it (after a failure, the old order with the error banner). A list answering an earlier command that
  arrives between the drop and the reorder's answer briefly shows the old order again; accepted, the reorder's own
  answer follows. The same gap exists in general: a sheet or dialog opened before a pending command's answer arrives
  works on the previous list (an edit sheet opened before an update's list arrives starts with, and compares against,
  the old name and colour); accepted. Every other change appears once the worker's list arrives.
- With a failed startup there is no worker; the window shows the startup error as before.

## Consequences

Every new table gets its commands in `StoreCommand` and its results in `StoreEvent`; views never call `Database`.
View tests use `Store::fake()`, which returns the worker's channel ends (`FakeWorker::emit`, `FakeWorker::commands`)
instead of starting a thread. Store tests use a real database in a temp dir and wait on the `notify` signal, never a
fixed sleep. Sending a whole list again is cheap for a studio's handful of rows; for the tables that grow, the last
amendment sends only the lists a command may have changed, each still whole.

## Amendment: bookings (2026-12-13)

Booking types and bookings (ADR 0013) add commands and events; the rules above stay.

- Commands: `AddType`, `UpdateType`, `DeleteType`, `ReorderTypes`, `SaveEntry`, `UpdateEntry`, `DeleteEntry`,
  `Watch` and `CountEntries`. The booking commands carry their `NewEntry` boxed (clippy's large-variant lint).
- At start the worker sends `Studios`, then `EntryTypes` (each, or its `Failed(Load)`), and no bookings until the UI
  has said which it shows. After every changing command (studio, type or booking) it sends, on an error first
  `Failed(Save)`, then, success or not, the lists (until the last amendment all of them, since then those the command
  may have changed). The one-event-per-failed-read rule holds per list: a list that cannot be read is a
  `Failed(Load)` in its place.
- The watch: the UI names up to two time ranges, the calendar's visible range and the booking sheet's day
  (`Watch { calendar, sheet_day }`; a third field since the last amendment). The worker keeps the last one, answers a
  watch with other ranges with `Entries(watch, list)` (the bookings meeting either range, each once, ordered by start
  then id; a watch without ranges answers an empty list without a query) and sends the list again after every command
  that may have changed it. The answer carries the watch it belongs to; the app replaces its bookings only if that has
  its current ranges and drops the answer of an earlier navigation. The
  app sends a different watch once and nothing for the same watch again, so views can ask every frame. It clears its
  bookings only when the `calendar` range changed (none is confirmed for the new range); a change of only `sheet_day`
  (the sheet opens, closes or moves to another date) keeps them until the answer arrives, so the calendar behind the
  sheet does not go blank.
- Counts: `CountEntries(CountOf::Studio | Type)` is answered with `EntryCount(of, n)` (the delete dialogs show it);
  a read error is a `Failed(Load)`. It changes nothing, so it is not followed by the lists.
- An edited booking is shown optimistically like the reorder above, whether the booking sheet saved it or a drag moved
  or resized it: with every `UpdateEntry` or `SaveEntry` of an edit it sends, the app gives the booking in its list
  the new values at once (`OH3App::show_update`) and keeps the list in the worker's order. A drag sends all of a
  booking's values, so a drop right after a save would otherwise send the old details and undo the save. The worker's
  next `Entries` replaces the list (the old values, with the banner, after a failed drag). For a refused save of the
  sheet the app does not wait for that list: it keeps the booking the edit replaced and puts it back on any failed
  answer (the worker's, or its own when the worker is gone), if the booking is still in the list; on success it drops it.

## Amendment: the booking sheet waits for its save (2026-12-16)

The general gap above ("a sheet closes at once and a failure only shows in the banner") no longer holds for bookings:
a refused save used to lose the typed text. The studio and booking type sheets, deleting and dragging still close or
save at once and show a failure in the banner.

- `StoreCommand::SaveEntry { save, editing, entry }` replaces `AddBooking`: it adds a booking, or replaces
  `editing`. `save` is a `SaveId`, one per attempt, counted up by `Dialogs` (not by a sheet, so an answer to a sheet
  that is gone cannot match the next one). `UpdateEntry` stays for the drag.
- The worker answers it with `StoreEvent::Saved(SaveId, Result<SavedId, Failure>)` first (`EntrySaved` without an id
  until the next amendment), then the lists as after every change. A failed save is that `Err` and no `Failed(Save)`,
  so the banner does not show it as well; a failed read of a list stays `Failed(Load)`, because the save itself
  worked.
- `Dialogs` hands the answer to the open booking sheet and ignores one whose id is not the sheet's current attempt.
  The sheet stays open and locked from Save to the answer: success closes it, a failure unlocks it with everything
  typed and shows the message above the buttons (the next attempt clears it). After half a second without an answer
  (a locked database waits up to 5 s) it adds "Saving …". The optimistic update of an edit stays (applied when the sheet
  sends it, and undone on a failed answer); the sheet's own draft never follows that list.
- The worker is gone (it panicked, or never started) when `Store::send` finds the command channel closed, or
  `try_events` finds the event channel disconnected once it is drained. The app turns that into a failed answer for the
  pending attempt, so the sheet is never locked for good. A panicking worker calls no `notify`, so while a save is
  pending the app asks for a repaint about once a second, and otherwise not.

## Amendment: customers and bookings, each command names its lists (2026-12-16)

"Entry" is a calendar entry from here on, "booking" the booking of ADR 0014. Customers and bookings grow over the years,
so sending every list after every command, as the first amendment did, would read and copy more with every year of use.

- Commands: `SaveCustomer` and `SaveBooking { save, editing, … }` like `SaveEntry`; the saves of an entry and a booking,
  `UpdateEntry` and `LinkEntry` carry today for the rule on deleted customers (ADR 0014); `ArchiveCustomer(id, today, now)`
  and `ArchiveBooking(id, now)`, whose date and time come from the app's clock (the worker reads none);
  `LinkEntry(entry, booking, today)`; `CheckCustomer(id, today)`, a read answered with `CustomerUpcoming(id, Upcoming)` for
  the delete dialog. The dialog takes only an answer that came after it asked; a gone worker fails the check as it
  fails a save, and the app asks for a repaint about once a second while one waits.
- `PublicCalendar { today }` (ADR 0026), a read answered with the one event `PublicCalendar(Result<PublicCalendarData,
  Failure>)` and no list: the days (`public_days`), the studios' ids, the types, the entries meeting the widened read
  range, the status of the bookings those entries are part of, and the planning. A failed read is in the answer as a
  `Load` failure, never also a `Failed`.
- Lists: `Customers` (archived ones included and flagged) and `Bookings` (those not archived, each with a summary of
  its entries). At start the worker sends `Studios`, `EntryTypes`, `Customers`, `Bookings`. After a command,
  successful or not, it sends only what `changes(&StoreCommand)` (`store/lists.rs`) names, in this order:

  | Command | Lists |
  | --- | --- |
  | studio add, update, reorder | studios |
  | studio delete | studios, bookings, entries |
  | type add, update, reorder | types |
  | type delete | types, entries |
  | `SaveCustomer`, `ArchiveCustomer` | customers |
  | `SaveBooking`, `ArchiveBooking` | bookings, entries |
  | `SaveEntry`, `UpdateEntry`, `DeleteEntry`, `LinkEntry` | bookings, entries |

  `changes` matches every command without a wildcard, so a new one does not compile until it names its lists. A list
  too few leaves the UI on old data without an error: when a command starts to touch another table, its row changes.
- The watched booking: `Watch.booking` names the booking whose page is open. Its entries come in an event of their
  own, `BookingEntries(booking, list)`, whatever its status. `Entries` leaves out those of a cancelled booking, and
  keeping the two apart means they cannot get into a calendar by mistake. "Entries" in the table means `Entries` if
  the watch has a range, then `BookingEntries` if it names a booking.
- A new watch is answered only with the parts that differ from the last one: other ranges with `Entries`, another
  booking with `BookingEntries`, no booking any more with nothing. The app compares the ranges only: an `Entries`
  answer asked for before the booking changed still counts, because no second one follows. It drops the
  `BookingEntries` of another booking than the watched one, and clears its entries only when the calendar's range
  changes and the booking's only when the booking does.
- `Saved(SaveId, Result<SavedId, Failure>)` answers every sheet's save. `SavedId` is the entry, customer or booking
  added or edited, so that a sheet opened from another can be answered with the new record. `Saved` can arrive a frame
  before the list with that record, and the list is missing if its read fails: whoever selects the id must cope with a
  lookup that finds nothing yet.
- The waiting for a save is shared (`crates/oh3-sheets/src/saving.rs`: `SaveState` with the lock, the delay, the
  failure, the focus and the status lines; a sheet implements `WaitingSheet`). Sheets can be stacked, each with at most one pending
  save; `Dialogs::saved` hands an answer to the sheet that waits for that id, `Dialogs::pending_saves` names all of
  them, and a gone worker fails every one in the same frame.
- Any other change that cannot be queued because the worker has ended shows in the banner: `OH3App::send` is the one place,
  for every command that names lists in `changes` and carries no save. A dragged entry goes back to its place then, and
  a new order of studios or entry types to the old one, as no list will come to put them there.
- The app keeps customers and bookings in a `Directory` (`crates/oh3-ui/src/directory.rs`), whose lookups by id are
  rebuilt only when a list arrives (a booking added in a sheet is put in at once, see below). An edited entry is shown
  at once in the calendar's entries and in the booking's, and a refused edit is put back in each list that still has it.
- An entry's `link` decides whose entry it is, never which list holds it. An edit that changes the link leaves the entry
  in the lists it was in until the worker answers: one unlinked from the watched booking is still among the booking's,
  one newly linked is not there yet. Whoever draws the watched booking's entries takes, from both lists, each entry
  once by id whose link is that booking: `entries_linked_to` (`app/booking_entries.rs`), ordered by start then id. Of an
  entry in both lists the one in `Entries` counts.
- **A save without a sheet** (2026-12-16, a booking's page): another status or the paid flag is sent as `SaveBooking` with a `SaveId` that no
  sheet has (`Dialogs::next_save`) and shown at once in the `Directory`. `OH3App::quick_saves` keeps what waits, in the
  order it was sent (`app/booking_changes.rs`): a list of bookings that comes meanwhile was read before, so what was picked is shown on
  it again; a failure goes to the banner, as there is no sheet to show it, and gives back the value of that field before. A quick save
  carries the other field as the page shows it, so one that fails while a later one of the other field succeeds is stored
  after all, and the next list shows it despite the banner. With the worker gone every one of them fails, before the page is
  drawn.
- **A booking saved in a sheet** replaces the one in the `Directory` as soon as its save is answered (`Dialogs::saved` returns it),
  with the entries of its summary moved to its day, as storage moves them. A new booking the list lacks is added without
  entries, as the last one, until the next list replaces it (its page can open at once). If the list cannot be read after the save, the app would go on with the old
  booking, and a status picked then, which sends all its data, would take the edit back.
- The watched customer (2026-12-17): `Watch.customer` names the customer whose page is open, and every page but the customer's
  clears it (`calendar_shown` sets it from the open page). Their entries and those of their live bookings come in an event of their own,
  `CustomerEntries(customer, list)`, by start then id (`entries_of_customer`): `Entries` holds the watched ranges only, and
  the customer's entries may lie anywhere. A new watch is answered with it only when the customer differs from the last one's
  (none any more: nothing), and it is sent again with the `Entries` list, that is after every command that names `Entries`
  (the table above): the entry commands, `SaveBooking`, `ArchiveBooking` and the delete of a studio or type. A read that fails
  is a `Failed(Load)` in its place. The app keeps the list with the customer it belongs to (`customer_entries`), drops
  an answer for another customer than the watched one, and clears it when the watched customer changes. The page asks
  `PageContext::customer_entries` and takes the list only when it is for its own customer: the frame in which the page
  changes still holds the one before. `None` is not "no entries": until the answer is there, or when the read failed, the page
  says the entries are not loaded.
- `OH3App::entries_known` says whether `entries` are an answer for the calendar's range: a view that would say "there are none"
  asks it first, because a failed read sends no list.

## Amendment: people working (2026-12-18)

The number of people working (ADR 0018) lives in the database, so it comes from the worker like the lists.

- `SetPeopleWorking(PeopleWorking)` stores it; its list is `Planning`, sent as `PeopleWorking(PeopleWorking)`. A failure
  is a `Failed(Save)` as for any change, followed by the stored number; a read that fails is a `Failed(Load)` in its
  place.
- At start the worker sends `Studios`, `EntryTypes`, `Customers`, `Bookings` and last `PeopleWorking` (`AT_START`). The
  app keeps it as `people_working: Option<PeopleWorking>`, `None` until the first answer: whoever reads it marks
  nothing while it is `None`.
- `AddType(TypeFields)` and `UpdateType(id, TypeFields)` carry the type's name, pattern and `needs_person` together
  (since ADR 0023 the planning role `staffing` in its place).
- The table of the last amendment gets a row:

  | Command | Lists |
  | --- | --- |
  | `SetPeopleWorking` | people working |

## Amendment: planning, people working and break (2026-12-19)

The break after an entry became a setting stored beside the number of people working (ADR 0018, amendment
"configurable break"). The two travel together as `Planning`; since 2026-12-22 the rest days are its third value
(amendment "planning, rest days").

- The list `Planning` is sent as `Planning(Planning)` (it replaces `PeopleWorking(PeopleWorking)`), read from the row in
  one query (`Database::planning()`); also last at start. The app keeps `planning: Option<Planning>`, `None` until the
  first answer; whoever reads it marks nothing while it is `None`. A step of the people working keeps the known break.
- `SetBreakLength(BreakLength)` stores the break; like `SetPeopleWorking`, a failure is a `Failed(Save)` followed by the
  stored planning. The table of the amendment "customers and bookings" gets a row:

  | Command | Lists |
  | --- | --- |
  | `SetBreakLength` | planning |

## Amendment: planning, rest days (2026-12-22)

The weekdays the studio is closed on ([0028](0028-rest-days.md)) are stored in the same row and travel in the same
`Planning`, read in the same query.

- `SetRestDay { day, rest }` makes one weekday a rest day or a working day again and keeps the others. It never carries
  the whole set, so quick clicks or a second app instance cannot undo each other's change. A failure is a `Failed(Save)`
  followed by the stored planning, as for the other two. The table of the amendment "customers and bookings" gets a row:

  | Command | Lists |
  | --- | --- |
  | `SetRestDay` | planning |

## Amendment: backups (2026-12-19)

The backups of ADR 0024 run on a second thread, `oh3-backup` (`crates/oh3-ui/src/backup.rs`, its loop in
`backup/worker.rs`, its timer in `backup/schedule.rs`), built like the storage worker: the UI thread holds `Backups`,
sends `BackupCommand`s (`SetSettings`, `Now`) and drains `BackupEvent`s once per frame, never blocking; the thread
calls `notify` after every event; `Backups::fake()` with `FakeBackupThread` serves view tests. The fake answers the
exit at once as written (`FakeBackupThread::EXIT_FILE`), or as `Gone` once its thread side was dropped, so a test that
drops an app on a fake does not wait for the timeout.

- It owns a connection of its own (`BackupSource`, ADR 0024), opened read-write but used only for `VACUUM INTO` and
  pragmas. It never touches the storage worker, never sends it a command and is never blocked by it.
- It owns the clock and the timer: it waits on its command channel at most a tick (60 s) or until the next interval
  backup is due, and compares the wall clock with the due time at every wake. Clock and tick are parameters of
  `Backups::start_with`, so tests move time on.
- Dropping `Backups` closes its channel and joins the thread without an exit backup (startup failed, tests).
  `Backups::finish_with_exit(timeout)` asks for the exit backup, closes the channel, waits for the answer up to the
  timeout and joins the thread, or leaves it running after a timeout. A panicked thread is logged, never re-raised;
  it shows as `gone()` and as `ExitOutcome::Gone`.
- Events: `Latest` (the newest backup in the folder) at start and after a folder change; `Running(kind)` before each
  write, then `Done` or `Failed`; `Skipped` for an interval backup with nothing changed. A connection that cannot be
  opened at start is a `Failed` without a kind; the thread opens it again before the next backup, and a failure then
  is that backup's `Failed`. A prune that could not delete a file is only logged.
- The drop order at exit is wired in `impl Drop for OH3App` (`app/backup_wiring.rs`, `finish_backups`): the `Store`
  first (its queued writes finish and its connection closes), then `finish_with_exit(30 s)` (the exit backup comes
  after the last write, and the backup connection closes last, so `-wal` and `-shm` go); the outcome is logged. A test
  with 300 queued writes fails with the order reversed. Like the `Store`'s `Drop`, it relies on eframe 0.38 dropping
  the `App` on the main thread, and it runs only from `Drop`, never inside a frame: `notify` (`request_repaint`) runs
  on the backup thread meanwhile. The backup thread starts only when the database opened.
- **The restore hands the `Store` over** (ADR 0024, Restore). `Backups::restore(picked, store)` sends the app's `Store`
  to the backup thread with the picked file and never blocks; if the thread is gone, the store comes back at once in
  `Err`. Until the answer the app has no store and sends nothing. The thread answers with one
  `BackupEvent::Restored(RestoreOutcome)`, after the pre-restore backup's own `Running` and `Done` (or `Failed`), which
  the status shows as any backup's. Commands and an exit queued after the restore run after it, so an exit backup holds
  the restored data.
  - Order on the thread: stage the picked file; drop the `Store` (its worker finishes the commands already queued and
    its connection closes); write the pre-restore backup through the `BackupSource`; drop the `BackupSource`; swap the
    file in; open it with `Database::open_in_with_backup` and `Store::start` a new store with the app's notify. The
    store goes before the backup, so a write still queued at the handover is in the pre-restore backup; the other way
    round it landed in the old file after the backup and was then replaced by the swap (a test with 300 queued writes
    shows it). The source, read-write as well, closes last, so `-wal` and `-shm` go; `swap_in` refuses the file while
    any side file is left.
  - `RestoreOutcome`: `Done { store, restored, pre_restore }` (the new store on the restored file); `Refused { store,
    detail }` (the file was refused, and the store is the same, untouched; or the pre-restore backup failed, and the
    store is a new one on the unchanged data); `Failed { store,
    detail, put_back }` (a new store on the old data: the swap was refused, `put_back` false, or the restored file did not
    open and the pre-restore backup was put back, `put_back` true); `Lost { detail, old_data }` (no store; `old_data`
    names where the old data is: the database file itself when the pre-restore backup failed and the database did not
    open again, else the pre-restore backup).
  - The notify is shared by the backup thread and the new store's worker (`Arc<dyn Fn() + Send + Sync>`, the app's
    closure behind a mutex). `BackupEvent` is neither `Clone` nor `PartialEq`, as the `Store` it may carry.
  - The backup connection is opened again at the next backup, on the file that is the database then; that backup is
    written even when nothing changed, as the first of a session. The pre-restore backup counts as the timer's last
    backup; nothing else of the restore touches the schedule.
  - `FakeBackupThread::take_restore` gives a view test the picked file and the store; it answers with `emit` of a
    `Restored` (a store for it: `Store::fake()`).
