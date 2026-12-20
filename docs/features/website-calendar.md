# Website calendar

The app writes, per studio and combined for all studios, the busy items of its calendar as files the studio's website
can show. Decision, rule and reasons: ADR 0026. The thread that times and writes them lives in `oh3-ui` (`website`), the
files' contents in `oh3-website`; this page is the app's side and what the user sees.

## Behaviour
- **What.** In `website/` of the data folder ([data storage](data-storage.md)): `studio-<uuid>.html` (the page) and
  `studio-<uuid>.json` (the studio's items) and `studio-<uuid>.ics` (the iCalendar file to subscribe to) for each
  studio, and always `studios.html`, `studios.json` and `studios.ics`, the calendar of all studios together (also with
  one studio, or none: then without items). Only changed files are written; those of removed studios go, `studios.*`
  stay. A rename or a new colour of a studio rewrites its own JSON and `.ics` and `studios.json`, and `studios.ics`
  when the studio has events.
- **Items** (`oh3_core::availability`, ADR 0026, amendment "entries, lanes and colours"): per studio one item per
  entry (a bound entry from its break before, none on a hand-over start, until its person is free; any other entry
  over its own time), and each "nobody free" span as one item in every studio. Not merged: items that overlap or touch
  stay apart (the page merges within a lane). Cut to the range and split at Berlin midnights
  (`oh3_core::item_days`, with the DST hull), one part per item and day.
- **The files' format.** One JSON format, version 3, for both kinds: `studios` holds per studio in the user's order
  `{"name","color","text"}`: the name (user text, written as an escaped JSON string), the app's light studio fill and
  the text colour on it, black or white by the APCA mark (`oh3_ui::studio_colors::{fill, contrast_mark}`), both as
  lowercase `#rrggbb`. Each item is `["09:30","12:30",0]`: from, until, the index of its studio; a day's items are
  sorted by start, then index. A studio's own file has its one studio and index 0 in every item. The HTML and the JSON
  are written in the same run. The page accepts only version 3: a file with another version, a studio that is not an
  object with a name and two `#rrggbb` colours, a day that is not a list, or any other shape of the file is refused with
  "Der Kalender konnte nicht geladen werden." A single item that is malformed (not a list, an unparsable time, an index
  that names no studio) is skipped, not refused: the app writes the files, and the page shows the rest.
- **The window:** the views show 10:00 to 22:00 (`HOURS`, written into the JSON as `hours`); a block that starts
  earlier or ends later is drawn cut at the edge (its label still says its real times, see "The blocks").
- **The page** (`assets/layout.js`, `labels.js`, `calendar.js`): every day is split into one lane per studio, in the
  file's order, in both views; the lane's background is a faint tint of its studio's colour, and the shading of the
  past and of days without data lies above it. More than one studio is the combined calendar: its day view has a small
  header per lane under the day's header (a dot in the colour and the name, cut with "…"), its week view thin lanes
  with coloured blocks and no visible text. A studio's own calendar has one lane, no lane header and text in both
  views. A legend at the bottom shows a swatch and the name of each studio. Colours and names reach the page only
  through the DOM API (text nodes, `setAttribute`, `style.setProperty` of a validated `#rrggbb`), never as HTML.
- **The blocks.** The page merges within a lane, on the items' real times: a studio's items of one day that share an
  instant are one block (one inside another and chains of overlaps too, also where they overlap only outside the
  window); items that only touch stay two blocks, with a hairline between them. Only then is each merged block cut to
  the window and, today, to now, for drawing; a block with nothing left to draw is not drawn;
  studios never merge. A block has its studio's colour and text colour and says "Studio 1 belegt" / "Studio 1 booked"
  (cut with "…" by CSS; no text under 30 minutes of the drawn length, nor in the combined week view). Its tooltip and
  accessible name are the text with the merged block's **real** times ("Studio 1 belegt 09:30–12:30"), not the cut
  ones: a block drawn from 10:00 (window) or from 11:00 (now, today) still says 09:30 if it starts then.
- **The tap line.** A click or tap on a block shows its tooltip text in a line under the toolbar (a polite live region)
  until the next block replaces it, a click elsewhere in the grid, or a navigation (‹ › Heute, Tag | Woche) clears it;
  this is how a touch screen reads a block without a tooltip.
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

## The subscription (iCalendar)
Beside the JSON, every studio has `studio-<uuid>.ics` and there is `studios.ics` for all studios (ADR 0026, amendment
"subscribable calendars"). Calendar apps subscribe to the URL once and keep fetching it.
- **Content.** The same anonymised items as the JSON, as events "<studio> belegt" in UTC, transparent (they do not
  block the subscriber's own time). A studio's items that share an instant are merged into one event; items that only
  touch stay two. Nothing is cut to the page's 10-22 window or to now. `studios.ics` is named "Alle Studios", has no
  colour and holds every studio's events; a studio's file carries its colour for Apple. The files hold no clock and
  no random value, so a run on the same data rewrites nothing.
- **Linking it on the website** (host and path are the website's own):
  - `webcal://<host>/<path>/studio-<uuid>.ics` for Apple and desktop Outlook
  - `https://calendar.google.com/calendar/r?cid=webcal://<host>/<path>/studio-<uuid>.ics` for Google
  - the plain `https://<host>/<path>/studio-<uuid>.ics` URL, to copy into Outlook.com ("Subscribe from web")
- **Server.** The web server should send `Content-Type: text/calendar; charset=utf-8` for `.ics` files.
- **Refresh.** The file asks for every 5 minutes, but clients choose their own interval: Apple lets the user pick it,
  Google takes hours.

## The Website tab
Fifth tab of the Configuration page ([configuration](configuration.md)), top to bottom: the folder's path and "Im Finder
zeigen" (the folder is made first if it is not there yet, as the default backup folder is); the last result of this
session ("Zuletzt erzeugt: So., 20.12.2026, 14:03" in Berlin time, "Fehlgeschlagen: <detail>" in the error colour, or
"Noch nicht erzeugt"); "Jetzt erzeugen"; the hint "Änderungen erscheinen 3 Minuten nach der letzten Änderung in den
Dateien."; last the list "Dateien je Studio" / "Files per studio", so that the status and the button stay in view
above it with many studios.

The list exists because the files are named by studio ID, so it says which is which. It has one block per studio in the
studio list's order (the name, below it `studio-<uuid>.html` and `studio-<uuid>.ics`, built with
`oh3_website::file_stem`), then "Alle Studios" with `studios.html` and `studios.ics` (`oh3_website::COMBINED_STEM`);
the `.json` names are not shown. The file names are weak, selectable text (mark and copy; they take no keyboard
focus), long text wraps. The list comes last, so the status and "Jetzt erzeugen" never move with the number of
studios.

The click is left in `WebsiteTabState`; the app takes it each frame and calls `Website::generate_now()`.
