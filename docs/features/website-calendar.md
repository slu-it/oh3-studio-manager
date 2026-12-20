# Website calendar

The app writes, per studio and combined for all studios, the busy days of its calendar as files the studio's website can
show. Decision, rule and reasons: ADR 0026. The thread that times and writes them lives in `oh3-ui` (`website`), the
files' contents in `oh3-website`; this page is the app's side and what the user sees.

## Behaviour
- **What.** In `website/` of the data folder ([data storage](data-storage.md)): `studio-<uuid>.html` (the page) and
  `studio-<uuid>.json` (the busy days) for each studio, and always `studios.html` and `studios.json`, the calendar of
  all studios together (also with one studio, or none: then without busy days). Only changed files are written; those
  of removed studios go, `studios.*` stay. A rename of a studio rewrites its own JSON and `studios.json`.
- **The files' format.** One JSON format, version 2, for both kinds: `studios` holds the names in the user's order
  (user text, written as escaped JSON strings), each busy part is `["10:00","11:00",[0,1]]`: from, until, the indices
  of its busy studios. A studio's own file has its one name and `[0]` in every part. In `studios.json` each day is
  cut wherever the set of busy studios changes (ADR 0026, amendment: "split by the busy set"), touching pieces with the
  same set are one. The page accepts only version 2; the HTML and the JSON are written in the same run.
- **The blocks' text.** A busy block says "Studio 1 und Studio 2 belegt" / "Studio 1 and Studio 2 booked" (the names
  joined by the browser's `Intl.ListFormat`), and "Alle Studios belegt" / "All studios booked" in a piece that names
  every one of several studios. A block shorter than 30 minutes shows no text; a longer one too small for its text cuts
  it with "…" (CSS); the whole text is the block's tooltip, and with the times its accessible name ("Studio 1 belegt
  10:00–12:00"). The names are set as text, never as HTML. Browsers without
  `Intl.ListFormat` (Safari before 14.1) get the list joined by hand.
- **When.** At start, 3 minutes after the last change, at a new Berlin date, after a restore and on "Jetzt erzeugen";
  not at exit (ADR 0026, "When it generates"). After a restore the files come 3 minutes after the restored lists
  arrive; a `Due` that went out during the swap is answered or given up after the 5-minute answer timeout. Only when
  the database opened: without one there is no thread.
- **Wiring** (`app/website_wiring.rs`, `WebsiteParts` in `OH3App::website`):
  - `StoreEvent::Studios`, `EntryTypes`, `Bookings`, `Planning` and `Failed` each call `Website::changed()` (a list
    that cannot be read after a write comes as a failure in its place); the customers and the entries do not.
  - `WebsiteEvent::Due(today)` becomes `StoreCommand::PublicCalendar { today }`. While a restore runs the app has no store:
    the date is kept and sent once the store is back, once. `StoreEvent::PublicCalendar(result)` goes to
    `Website::answer()`.
  - `Done` and `Failed` make the `WebsiteStatus` (`app/website_status.rs`): the last result and whether a run of
    failures is on. A failure reaches the banner (`FailureKind::Website`, "Die Kalender für die Website konnten nicht
    erzeugt werden.") when it is the first of a run (no `Done` since the last failure) or from "Jetzt erzeugen". A thread
    found gone is a failure once; if it said why in the same frame, that failure stays.
  - A restore keeps the thread, the status and the tab.
- **Not yet there:** the upload to the website (ADR 0026, Consequences).

## The Website tab
Fifth tab of the Configuration page ([configuration](configuration.md)), top to bottom: the folder's path and "Im Finder
zeigen" (the folder is made first if it is not there yet, as the default backup folder is); the last result of this
session ("Zuletzt erzeugt: So., 20.12.2026, 14:03" in Berlin time, "Fehlgeschlagen: <detail>" in the error colour, or
"Noch nicht erzeugt"); "Jetzt erzeugen"; the hint "Änderungen erscheinen 3 Minuten nach der letzten Änderung in den
Dateien." The click is left in `WebsiteTabState`; the app takes it each frame and calls `Website::generate_now()`.
