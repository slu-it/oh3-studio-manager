# Website calendar

The app writes, per studio and combined for all studios, the busy items of its calendar as files the studio's website
can show. Decision, rule and reasons: ADR 0026. The thread that times and writes them lives in `oh3-ui` (`website`), the
files' contents in `oh3-website`; this page is the app's side and what the user sees.

## Behaviour
- **What.** In `website/` of the data folder ([data storage](data-storage.md)): `studio-<uuid>.html` (the page) and
  `studio-<uuid>.json` (the studio's items) and `studio-<uuid>.ics` (the iCalendar file to subscribe to) for each
  studio, and always `studios.html`, `studios.json` and `studios.ics`, the calendar of all studios together (also with
  one studio, or none: then without items). Only changed files are written; those of removed studios go, `studios.*`
  stay. A rename or a new colour of a studio rewrites its own JSON and `.ics` and `studios.json`; a rename also rewrites
  `studios.ics` when the studio has events (`studios.ics` carries no colour). Renaming an entry type rewrites the `.ics`
  files that hold entries of it, and no `.json` or `.html`. Deleting one sets its entries' type to none: their `.ics`
  files are rewritten, and when the type binds a person its breaks and "nobody free" items go, so the JSON of every
  studio can change too. No `.html` changes in either case.
- **Items** (`oh3_core::availability`, ADR 0026, amendment "entries, lanes and colours"; they feed only the JSON): per
  studio one item per entry (a bound entry from its break before, none on a hand-over start, until its person is free;
  any other entry over its own time), and each "nobody free" span as one item in every studio. Not merged: items that
  overlap or touch stay apart (the page merges within a lane). Cut to the range and split at Berlin midnights
  (`oh3_core::item_days`, with the DST hull), one part per item and day.
- **Rest days** (ADR 0028). Every rest day from the generation day on is fully blocked: its days hold exactly one whole
  day item per studio (`oh3_core::close_rest_days`), in place of what they held. The bookings of those days stay in the
  `.ics` files. Past days are never rest days.
- **The files' format.** One JSON format, version 3, for both kinds: `studios` holds per studio in the user's order
  `{"name","color","text"}`: the name (user text, written as an escaped JSON string), the app's light studio fill and
  the text colour on it, black or white by the APCA mark (`oh3_ui::studio_colors::{fill, contrast_mark}`), both as
  lowercase `#rrggbb`. Each item is `["09:30","12:30",0]`: from, until, the index of its studio; a day's items are
  sorted by start, then index. A studio's own file has its one studio and index 0 in every item. `"rest":[0,6]`, the
  selected rest days as weekdays with 0 for Monday (`[]` for none), is written between `hours` and `studios`; a file
  without it counts as none, anything but a list of whole numbers 0 to 6 is refused. The HTML and the JSON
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
- **The time zone.** The toolbar's label ends with the zone of the times shown, in lighter text, for visitors
  elsewhere: "Monday, 21 Dec 2026 · CET (UTC+1)", in German "MEZ (UTC+1)", in summer "CEST (UTC+2)" / "MESZ (UTC+2)".
  It is that of the shown days, not of now. The day the clocks change has its new zone (the change is at night); the
  week view of that week names both: "CET (UTC+1), Sun CEST (UTC+2)". It is always Berlin's (`zoneLabel` in
  `calendar.js`), whatever the visitor's clock. In a frame under 640 px the label has a row of its own below the
  buttons, so that stepping through days of different length does not move the grid. The `.ics` files need no such
  note: their times are UTC, and the subscriber's app converts them.
- **The lines.** The grid's frame, the lines beside the time axis, under the headers and between the lane headers, and
  the buttons' edges are a mid grey with 3:1 contrast against white (`--line`); the line between two days, in the same
  grey, is 2 px instead of 1 px. The hour lines and the lines between lanes lie on the tint and stay faint
  (`--line-inner`).
- **A rest day** (ADR 0028) is one neutral grey block over all lanes and the whole window in both views and both kinds
  of calendar, with "Ruhetag" / "Closed" as its text (also in the combined week view), tooltip, accessible name and tap
  line, without times. Today it is cut at now (nothing left: no block; under 30 minutes: no visible text). A past day
  stays shaded without a block, a day outside `from..until` stays without data.
- **The blocks.** The page merges within a lane, on the items' real times: a studio's items of one day that share an
  instant are one block (one inside another and chains of overlaps too, also where they overlap only outside the
  window); items that only touch stay two blocks, with a hairline between them. Only then is each merged block cut to
  the window and, today, to now, for drawing; a block with nothing left to draw is not drawn;
  studios never merge. A block has its studio's colour and text colour and says "Studio 1 belegt" / "Studio 1 booked"
  (cut with "…" by CSS; no text under 30 minutes of the drawn length, nor in the combined week view). Its tooltip and
  accessible name are the text with the merged block's **real** times ("Studio 1 belegt 09:30–12:30"), not the cut
  ones: a block drawn from 10:00 (window) or from 11:00 (now, today) still says 09:30 if it starts then. The rest
  day's block is the exception: its own text and no times.
- **The tap line.** A click or tap on a block (the rest day's too) shows its tooltip text in a line under the toolbar
  (a polite live region) until the next block replaces it, a click elsewhere in the grid, or a navigation (‹ › Heute,
  Tag | Woche) clears it; this is how a touch screen reads a block without a tooltip.
- **When.** At start, 3 minutes after the last change (a change of the rest days is one, through
  `StoreEvent::Planning`), at a new Berlin date, after a restore and on "Jetzt erzeugen";
  at exit only when a change still waits for its 3 minutes or for its data (ADR 0026, amendment "made at exit";
  [Upload](#upload), "At exit"). After a restore the files come 3 minutes after the restored lists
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
  - A restore keeps the thread, the status and the tab, and the upload's settings, the password in memory and a
    password load that runs (`OH3App::start_again`).
- **The upload** to the web host: [Upload](#upload).

## Upload
With the upload on, the website thread copies the files to a folder on the studio's web host by SFTP after it wrote them
(ADR 0027; the crate `oh3-upload` does the transfer, the thread in `oh3-ui` the timing). The Website tab's section for it is
[below](#the-website-tab); this is the background side.
- **Settings** (`oh3_ui::settings::UploadSettings`, in `settings.ron` beside the backup settings; keys in
  [configuration](configuration.md)): on or off, server, port (default 22), user, folder, and the trusted host key with
  the `host:port` it was trusted for. A key is only valid for its server: loading a key stored for another `host:port`,
  or saving with another host or port, drops it. The password is not among them: it is in the keychain, or in the
  `0600` file where there is none (ADR 0027, "The password").
- **The password at start.** With the upload on and its settings complete, the app loads the password once at start on
  a short-lived thread `oh3-secret` (it can wait for D-Bus or a macOS prompt), keeps it in memory (its `Debug` is
  `***`) with where it was found, and then sends the website thread `WebsiteCommand::SetUpload` with the server, the
  password and the trusted key (`app/upload_wiring.rs`). No stored password sends `SetUpload(None)` and the upload
  status `NoPassword`; a password that cannot be read, or a load that ended without an answer, sends `None` too, and the
  upload status says why. With the upload off or its settings incomplete, nothing is loaded and nothing is sent: the
  thread starts without an upload, and the upload status stays empty. A configuration sent (at start, or by the tab
  after a save or a trusted key) starts a new run of upload failures for the banner and clears a status of no
  password, an unreadable password or off.
- **When it runs.** After every write that worked (`Done`) while an upload is set and not stopped, with a deadline of
  60 s; `SetUpload` itself uploads nothing: the first upload comes with the next run, and sends all files.
- **The map.** The thread keeps, for the session, the bytes it last uploaded per file; a file goes up when its bytes
  differ or the server lacks it. `SetUpload` empties the map; a failed upload keeps it (ADR 0027, "What is uploaded").
- **Retries and stops.** A failed upload that trying again can help (`UploadError::retries()`: unreachable, timeout,
  folder, file, local, other) is tried again alone, without making the files again, 5 minutes later on the wall clock
  (`website::RETRY`; `website/retry.rs`), until one works; a run that comes earlier uploads too and ends the retry. A
  refused login, an unknown or a changed key stop the uploads until the next `SetUpload` (after a save, or after
  trusting a key). A clock set back brings the retry to at most 5 minutes from now.
- **Events and status.** `WebsiteEvent::Uploaded { at, uploaded, removed, manual }` and `UploadFailed { at, error,
  manual }` (`manual`: "Jetzt erzeugen" asked for the run; never for a retry) make the upload slot of the
  `WebsiteStatus`: `LastUpload::Done`, `Failed` (an unknown or changed key keeps its keys for the prompt to trust one),
  `Off`, `NoPassword`, `PasswordUnreadable` or `PasswordLoadEnded`. A failure reaches the banner (`FailureKind::WebsiteUpload`, "Die Website-Dateien
  konnten nicht hochgeladen werden.") when it is the first of a run of upload failures or from "Jetzt erzeugen", as for
  the files; the two runs of failures are counted apart.
- **Saving, testing and trusting** (the tab returns `UploadRequest`s; `app/upload_actions.rs`; ADR 0027, "What the tab
  asks of the app"). A save keeps the settings at once and stores a typed password on a thread of its own; the website
  thread gets the new configuration after that answer (a failed save keeps the old password and says so). A save with the upload on and no password in
  memory loads it again, as the start does. A save does not upload; the next run does. "Verbindung testen" runs on a thread of its own with the fields as they stand, the
  typed or the stored password and the key trusted for that server; its result names the server tested and stays until the
  next test, a save or `UploadRequest::ClearTest` (sent when the tab or the page is left). Trusting a key for the saved server saves it and lets the website thread upload again; for a
  server not saved yet it waits as a pending trust for the save of that server.
- **At exit** (`Website::finish`, called first in `Drop for OH3App`, while the storage worker still runs; the backups
  end after it). The app sends `WebsiteCommand::Exit { deadline }` with the end of a 15 s budget (`EXIT_BUDGET`), and
  the thread answers what is left (`ExitWork`):
  - `Nothing` (no change waits, no failed upload waits): it ends at once, and the app closes as before.
  - `Data(date)`: a change waits for its 3 minutes, or a `Due` for its answer. The app asks the store for the data and
    waits for the answer (`Store::wait_public_calendar`, the other events dropped) until the deadline, and hands it
    over; the thread writes the files (also with the upload off) and uploads them with the deadline. Without data (a
    restore runs, so there is no store, or none came in time) it only uploads a failed upload again.
  - `UploadOnly`: only a failed upload waits: it goes up again with the deadline.

  A change whose store events no frame took in before the window closed is unknown to the website thread, so it is
  not made at exit; the next start makes it.

  The app waits for the answer and for the thread's end with the deadline, never longer: the transport cannot bound a
  name lookup or a dead host by itself, so a thread still busy when the budget is over is left running on its own
  (its handle dropped, logged), and the process ends anyway. Closing takes at most 15 s longer.

## The subscription (iCalendar)
Beside the JSON, every studio has `studio-<uuid>.ics` and there is `studios.ics` for all studios (ADR 0026, amendment
"subscribable calendars"). Calendar apps subscribe to the URL once and keep fetching it.
- **Content** (ADR 0026, amendment "entry types in the subscriptions"; `oh3_core::studio_entries`). One event per
  calendar entry, never merged, "<studio>: <type>" ("Studio 1: Fotoshooting"), "<studio> belegt" without a type, with
  the entry's own times in UTC, transparent (they do not block the subscriber's own time). No breaks and no "nobody
  free" time, so a slot can look free although it cannot be booked: the page and the app are the reference. Every entry
  but those of a requested or cancelled booking that overlaps the range of days, not cut to it, not split at midnight,
  not cut to the page's 10-22 window or to now. Type names are public; customer, booking, title, note and entry id are
  in no file. `studios.ics` is named "Alle Studios", has no colour and holds every studio's events; a studio's file
  carries its colour for Apple. Every file has, before the timed events, one transparent all-day event "Ruhetag" per
  rest day of the range, once in `studios.ics` (ADR 0028); the studios' own events stay on those days. The files hold
  no clock and no random value, so a run on the same data rewrites nothing.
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
Dateien."; then the upload section ([below](#the-upload-section)); last the list "Dateien je Studio" / "Files per
studio", so that the status and the buttons stay in view above it with many studios.

The list exists because the files are named by studio ID, so it says which is which. It has one block per studio in the
studio list's order (the name, below it `studio-<uuid>.html` and `studio-<uuid>.ics`, built with
`oh3_website::file_stem`), then "Alle Studios" with `studios.html` and `studios.ics` (`oh3_website::COMBINED_STEM`);
the `.json` names are not shown. The file names are weak, selectable text (mark and copy; they take no keyboard
focus), long text wraps.

The click is left in `WebsiteTabState`; the app takes it each frame and calls `Website::generate_now()`.

### The upload section
`pages/website/upload_view.rs` draws it, `upload_form.rs` holds the fields and what is wrong with them,
`upload_text.rs` the error texts. It reads an `UploadView` and returns an `UploadRequest` ([Upload](#upload)); it
starts no thread and stores nothing. Top to bottom:
- The heading "Hochladen (SFTP)" and the checkbox "Auf einen Server hochladen (SFTP)" / "Upload to a server (SFTP)".
- While it is ticked, the fields, each a label above a single-line field (the look of the sheets' fields, 44 pt high):
  "Server" (hint "z. B. ssh.example.de"), "Port" (digits only: other characters are dropped as typed), "Benutzer",
  "Passwort" (dots; the hint "gespeichert" while a password is stored, and an empty field keeps it; "wird geladen …"
  while the app does not know yet, see "The password's three states" below) and "Ordner" (the
  placeholder "Anmeldeordner", and a weak line: empty is the folder after login, "kalender" lies inside it,
  "/html/kalender" is absolute). Every field has its label as its accessible name; the password's value is not in the
  accessibility tree (egui gives a password field's value as bullets, one per character).
- **Problems** under a field, in the error colour, once the field was edited or the focus left it: "Bitte einen Server
  angeben." (host empty), "Bitte einen Benutzer angeben.", "Port von 1 bis 65535." and "Bitte ein Passwort angeben."
  (the load found none stored and none is typed). While any holds with the box ticked, both buttons are disabled; a fresh form shows
  no message before the user touches a field, though its buttons are disabled already.
- The buttons in one row, each under an id of its own, so that the focus stays on it while the lines around it change:
  "Speichern" (also with the box unticked, so that "off" can be saved) and, while ticked, "Verbindung testen". Both
  return their request with the settings of the **saved** settings' clone edited with the fields (the clone keeps the
  trusted key, which `UploadSettings` drops for another host or port; an invalid port keeps the saved one) and the typed
  password, `None` when the field is empty. A save clears the typed password at once (a password typed before the box
  was unticked is not sent with the save of "off"); a test keeps it. While a save runs the button reads "Wird
  gespeichert …" and is disabled, while a test runs "Teste …".
- Under the buttons, each line only when it applies, in this order: the save ("Gespeichert.", "Passwort nicht
  gespeichert: <detail>" or "Speichern nicht abgeschlossen: <detail>", the last two in the error colour); the file
  warning whenever the password is in the fallback file ("Kein Schlüsselbund gefunden: …", in the warning colour); the
  test ("Verbindung in Ordnung.", the same with "Der Ordner fehlt und wird beim Hochladen angelegt.", "Kein Passwort.",
  or the error); the note "Schlüssel vertraut, wird mit „Speichern“ übernommen." while a pending trust is for the
  form's server; the last upload ("Hochgeladen: So., 20.12.2026, 14:03", "Hochladen fehlgeschlagen: <error>" in the
  error colour, "Passwort nicht lesbar: <detail>", "Das Passwort konnte nicht geladen werden."; none for "off").
- **The password's three states** (`PasswordState` in the `UploadView`): `Unknown` (not loaded, no load runs),
  `Loading`, `Known(Option<Where>)`. With the box ticked and `Unknown` the tab returns `UploadRequest::LoadPassword`
  once per form (not in every frame, and not before the box is ticked), and the app loads the password on its own
  thread though the saved upload is off. While `Unknown` or `Loading` the field's hint is "wird geladen …" and an empty
  field is no problem, so "Speichern" and "Verbindung testen" stay enabled when the rest is valid. `Known(None)` shows
  "Bitte ein Passwort angeben."; `Known(Some)` the hint "gespeichert". With the upload on and complete at start and no
  password stored, the last-upload line reads "Kein Passwort gespeichert, es wird nichts hochgeladen." (warning colour).
- **Error texts** (`upload_text::error_text`): a sentence, then ": <detail>" where there is one (a detail `X: X` shows
  once): "Server nicht erreichbar", "Zeitüberschreitung", "Anmeldung abgelehnt: Benutzer oder Passwort falsch", "Keine
  Schreibrechte im Ordner <path>" (a folder the server refuses), "Ordner <path> nicht nutzbar" (the path `.` reads
  "Anmeldeordner": "Keine Schreibrechte im Anmeldeordner", "Anmeldeordner nicht nutzbar"), "Datei <name> nicht hochgeladen" (a file
  has no path, so a refused file is this too), "Lokale Datei nicht lesbar", "Fehler".
- **The key prompt** takes the place of the error text for a test or an upload that failed on the host key. An unknown
  key: "Neuer Server-Schlüssel (ssh-ed25519): SHA256:…" (selectable), "Vergleichen Sie ihn mit den Angaben Ihres
  Anbieters." and "Schlüssel vertrauen". A changed key: in the error colour "Der Schlüssel des Servers hat sich
  geändert. Bisher: … Jetzt: …", "Prüfen Sie das mit Ihrem Anbieter, bevor Sie ihm vertrauen." and "Neuen Schlüssel
  vertrauen". Once the offered key is the saved settings' trusted key, the prompt (of the test or of the upload status)
  gives way to the weak line "Schlüssel vertraut, wird beim nächsten Hochladen verwendet.". The button returns `Trust` with the key shown and, for a test, the server the test ran against
  (`TestState` carries it), for the upload status the saved settings' server. Tab order: the checkbox, the fields, the
  buttons, then the trust buttons.
- **The form's life.** `WebsiteTabState` makes the fields from the saved settings when the section is first drawn and
  again when a save changed the shown settings (a change of the trusted key alone keeps the edits). Leaving the tab or
  the page drops unsaved edits and the typed password: `pages::show` calls `WebsiteTabState::leave()` on every frame on
  another page or tab and, if there was a form, returns `UploadRequest::ClearTest`, so the app forgets a finished
  test. The typed password is never in a `Debug` text of the tab.
