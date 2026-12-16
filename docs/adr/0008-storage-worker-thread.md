# 0008. Storage worker thread: one thread owns the database, the UI holds the last confirmed list

- **Status:** Accepted; amended 2026-12-13 (bookings)
- **Date:** 2026-12-13

## Context

The UI conventions forbid blocking I/O in `ui()`. Every SQLite statement is blocking I/O, and with the 5 s busy
timeout (ADR 0003) one write that waits for another connection's lock would freeze the window for up to 5 s.
`rusqlite::Connection`, and so `Database`, is `Send` but not `Sync`: one thread at a time may use it.

## Decision

- One worker thread, named `oh3-storage`, owns the `Database` once startup has opened it
  (`crates/oh3-app/src/store.rs`). The UI thread holds a `Store`: it sends `StoreCommand`s (add, update (name and
  colour), delete, reorder studios) and drains `StoreEvent`s once per frame, never blocking (`std::sync::mpsc`).
- The worker sends the full studio list (`StoreEvent::Studios`) when it starts and after every command, read back
  from the database (and more since the amendment below). A failing command first sends `StoreEvent::Failed` of kind
  `Save` (the `StorageError`'s technical text), then the list as the database now holds it. If reading the list fails (at start or after a command), a
  `Failed` of kind `Load` is sent instead of the list (so a command and a read that both fail send a `Save` and a
  `Load` failure and no list). The kind decides the banner's wording: "could not be saved" or "could not be loaded".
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
fixed sleep. Sending the whole list after every command is cheap for a studio's handful of rows; a table with many
rows will need a narrower event (an ADR amendment when it comes).

## Amendment: bookings (2026-12-13)

Booking types and bookings (ADR 0013) add commands and events; the rules above stay.

- Commands: `AddType`, `UpdateType`, `DeleteType`, `ReorderTypes`, `AddBooking`, `UpdateBooking`, `DeleteBooking`,
  `Watch` and `CountBookings`. The booking commands carry their `NewBooking` boxed (clippy's large-variant lint).
- At start the worker sends `Studios`, then `BookingTypes` (each, or its `Failed(Load)`), and no bookings until the UI
  has said which it shows. After every changing command (studio, type or booking) it sends, on an error first
  `Failed(Save)`, then, success or not, `Studios`, `BookingTypes` and, if the watch has a range, `Bookings`. Everything
  is sent, not only what the command touched: simpler to reason about, and a studio's handful of rows and an indexed
  range query are cheap. The one-event-per-failed-read rule holds per list: a list that cannot be read is a
  `Failed(Load)` in its place.
- The watch: the UI names up to two time ranges, the calendar's visible range and the booking sheet's day
  (`Watch { calendar, sheet_day }`). The worker keeps the last one, answers `Watch` with `Bookings(watch, list)`
  (the bookings meeting either range, each once, ordered by start then id; an empty watch answers an empty list
  without a query) and sends the list again after every changing command. The answer carries the watch it belongs to;
  the app replaces its bookings only if that is its current watch and drops the answer of an earlier navigation. The
  app sends a different watch once and nothing for the same watch again, so views can ask every frame. It clears its
  bookings only when the `calendar` range changed (none is confirmed for the new range); a change of only `sheet_day`
  (the sheet opens, closes or moves to another date) keeps them until the answer arrives, so the calendar behind the
  sheet does not go blank.
- Counts: `CountBookings(CountOf::Studio | Type)` is answered with `BookingCount(of, n)` (the delete dialogs show it);
  a read error is a `Failed(Load)`. It changes nothing, so it is not followed by the lists.
- An edited booking is shown optimistically like the reorder above, whether the booking sheet saved it or a drag moved
  or resized it: with every `UpdateBooking` it sends, the app gives the booking in its list the new values at once
  (`OH3App::show_update`) and keeps the list in the worker's order. A drag sends all of a booking's values, so a drop
  right after a save would otherwise send the old details and undo the save. The worker's next `Bookings` replaces the
  list (the old values, with the banner, after a failure).
