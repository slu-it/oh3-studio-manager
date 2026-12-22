# 0026. Public availability calendars: an anonymised rule, static files per studio, generated on a thread of its own

- **Status:** Accepted; amended 2026-12-20 (combined calendar and studio names; entries, lanes and colours, which
  replaces parts of the first amendment; subscribable calendars (iCalendar)) and 2026-12-22 (rest days; entry types in
  the subscriptions, which replaces parts of "subscribable calendars")
- **Date:** 2026-12-20

## Context

The studio's website is to show, per studio, when the studio can be booked: a day view and a week view, from today
on. The data must be anonymised: a slot is busy or not, never who booked it or what kind of entry it is. The planning
rules of ADR 0018 and 0023 apply: a person bound by a shooting needs a break, and when nobody of the team is free, no
studio can be booked even if its room is empty.

The app runs on one Mac with a local SQLite file (ADR 0003) and is to stay so: no server. The calendars are therefore
generated as static files and uploaded to the website (a later step; this ADR covers the generation into a local
folder). A series of edits should not produce a series of uploads: the files are made after 3 minutes without a
change. The production web server's cache headers are unknown.

Decided with Stefan on 2026-12-20. Nothing is measured here; the rule is decided.

## Decision

### Which entries ("website entries")

Every entry except those of a booking whose status is **cancelled** or **requested**, and those of an archived booking
(the store never reads them, as for the app's calendar; ADR 0014). Standalone entries (also
"Blockiert") count. The entries of a requested or cancelled booking are dropped before every rule below: they never
show, neither in their studio nor through the person rules.

### The rule (`oh3_core::availability`)

The busy time of a studio S is the union, merged (spans that touch join: 10–12 and 12–13 give 10–13), of:
1. **Its entries:** every website entry in S over `[start, end)`, whatever its planning role (Binds, NeedsFree,
   Marker).
2. **Person spans:** every website entry in S of a type that binds (`StaffingRole::Binds`) over
   `[start − break, free)`:
   - `free` is when the person is free (ADR 0018): `end + break`, or the start of the entry of the same booking that
     takes its break (the hand-over).
   - An entry whose start took a break (it continues the person of its booking) gets no break before it: its span
     starts at its start.
   - The break before is the break a new shooting booked on the website would need before the person goes on to this
     one; the break after is the person's own.
3. **Nobody free:** in **every** studio, wherever the person spans of rule 2 (all studios together) number **at least**
   the people working.

The break and the people working are the stored `Planning` at generation time. Bound = an entry of a type with the role
Binds; an entry without a type or of a type not in the list is not bound (it counts in rule 1 only).

Examples (break 30 minutes; N people working):
- N = 1: A bound 10:00–12:00 in S1 → S1 busy 09:30–12:30, and every studio busy 09:30–12:30.
- N = 2: A bound 10–12 in S1, B bound 13:00–14:00 in S2 (other bookings): the spans 09:30–12:30 and 12:30–14:30 only
  touch → no all-studio block; S1 09:30–12:30, S2 12:30–14:30.
- N = 2: A 10–12 in S1, B 12:45–14:00 in S2: the spans overlap 12:15–12:30 → every studio busy 12:15–12:30 (a new
  shooting there would leave nobody a break).
- Two ending together, N = 2: A and B bound 10–12 in S1 and S2 → every studio busy 09:30–12:30. The mirror, one into
  two: A 10–12 in S1, B and C bound 12:00–13:00 in S2 and S3 (another booking than A), N = 3: three spans over
  11:30–12:30 → every studio busy 11:30–12:30; S2 and S3 busy 11:30–13:30. With N = 2, B and C alone already fill
  11:30–13:30: every studio busy 11:30–13:30.
- Hand-over, N = 1: E 10–12 in S1 and F 12:10–13:00 in S2, same booking: E's span 09:30–12:10, F's 12:10–13:30 (no
  break before F) → S1 09:30–12:10, S2 12:10–13:30, every studio 09:30–13:30. The same with N = 2: no all-studio block.
- A NeedsFree or Marker entry 10–12 in S1: S1 busy 10–12 only; no break, never counted.
- A requested booking's shooting: nothing anywhere.
- Edges of a day: bound 23:00–23:45 → day 1 busy 22:30–24:00, day 2 00:00–00:15. Bound 00:10–01:00 → the day before
  busy 23:40–24:00.

### Range and days

- From the generation day (Berlin) 00:00 until the end of the same date 12 months later (inclusive; 29 February gives 28
  February). The entries are read 60 minutes (`BreakLength::MAX`) wider on each side, plus every entry overlapping;
  the spans are cut to the range.
- The spans are split per Berlin day and written as Berlin wall-clock minutes, exactly (no rounding); a span to
  midnight ends at `24:00`. A span over the spring-forward gap keeps its wall times (01:30–03:30). In the repeated
  fall-back hour a span is written as the hull of its wall times on that day (from its earliest to its latest wall time).

### Files

- Folder `<data folder>/website/`, beside the default `backups/`, created when missing.
- Per studio (all studios; their order does not matter) `studio-<uuid>.html` and `studio-<uuid>.json`, named by
  the studio's id so that a rename keeps the iframe's address.
- A file is written only when its content changed: a temp file `.<name>.tmp` in the folder, then a rename over the old
  one. This is the one place where a rename replaces a file other than the restore (`safety.md`): the files are
  generated, in a folder of our own, and can be made again at any time.
- Files of the pattern `studio-<uuid>.html|json` of studios that no longer exist, and temp files of ours, are removed.
  Nothing else in the folder is touched (no directories, no symlinks, no foreign names).
- A symlink or a directory under a current studio's file name is never replaced: the run stops with an error
  (`WebsiteError::NotAFile`) naming it, and the studios after it are not written in that run.

### The JSON

Written by hand (no serde). Since the amendment "combined calendar and studio names" it holds the studios' names
(escaped) and the format is version 2; the example below is version 1.

```json
{"version":1,"from":"2026-12-20","until":"2027-12-20","hours":[7,23],
 "busy":{"2026-12-21":[["09:30","12:30"],["14:00","24:00"]]}}
```

Days with nothing busy are left out. No generation time: it would change the file on every run, and only a changed
file is written (and later uploaded); `from` changes once a day. `hours` is the window the views show, a constant of
the generator: 10:00 to 22:00 since 2026-12-20 (Stefan; first 07:00 to 23:00). An item that starts earlier or ends
later is cut at the window's edge.

### The page

- The calendar's JavaScript, CSS and an HTML template are source files of the `oh3-website` crate; each studio's HTML
  is the template with both inlined and its JSON file name filled in. No heading; the studios' names come only through
  the JSON (amendment below).
- It fetches its JSON with `fetch(name + "?t=" + Date.now(), { cache: "no-store" })`: the query defeats proxies and
  CDNs, `no-store` the browser cache, whatever the server's headers say. A failure shows a short message.
- Toolbar: ‹ Heute ›, the date or the week's range with the time zone of the times shown ("CET (UTC+1)", since
  2026-12-22: customers abroad must see that the times are the studio's), a Tag | Woche toggle. A week starts on
  Monday. The first view is the week where the frame is at least 600 px wide, else the day.
- "Now" is the visitor's clock in Europe/Berlin (`Intl`), so a JSON made days ago still shows today right. The day view
  goes from today, the week view from the current week, neither beyond `until`. Time already past (earlier days of the
  week, past hours of today) is shaded and shows no busy blocks; days outside `from..until` are shaded as without data.
- A busy block says "Belegt" / "Booked" and carries the times in its accessible name (since the amendment below:
  "{Studio} belegt"). Free time is blank.
- German where `navigator.language` starts with `de`, else English.
- A neutral light look: white, grey blocks, the system font; the colours are CSS variables at the top of the file.

### When it generates (thread `oh3-website`)

- At start, once the store is up; 3 minutes after the last change to calendar data (every change starts the 3 minutes
  again); when the Berlin date changes (wall clock, checked at least every 60 s, as the backups do, ADR 0024); and on
  "Jetzt erzeugen". A restore counts as a change: the restored lists arrive at the new store's start, and the files
  follow 3 minutes later. Not at exit: the next start makes them.
- A change is what the storage worker reports anyway: it sends the studios, the entry types, the bookings or the
  planning again after every command that may have changed them (an entry's change sends the bookings, whose summaries
  name their entries; ADR 0008), and all of them at start, also after a restore. The app counts each such list as a
  change, and a storage failure too (a list that cannot be read after a write comes as a failure in its place); the
  customers' list does not count. A failed command sends its lists too: one extra run, which writes
  nothing, as the files did not change.
- The storage worker stays the only owner of the database (ADR 0008): the thread asks for its data through the app,
  which sends `StoreCommand::PublicCalendar` and hands the answer on. No connection of its own: a third connection
  would keep `-wal`/`-shm` beside the database and make a restore's swap refuse (ADR 0024).
- The thread runs the rule, renders and writes. The app shows the last result on the Configuration page's tab
  "Website" (folder, last result, "Jetzt erzeugen"; the whole tab: feature page "website calendar"). A failure also
  goes to the banner (`FailureKind::Website`): the first of a run of failures, and every failed "Jetzt erzeugen".

### Crate

A new crate `oh3-website` between `oh3-core` and `oh3-ui` (ADR 0022 layering): the page's sources, the rendering and the
file writing; it depends on `oh3-core` only and takes the folder as a path. The thread lives in `oh3-ui`, as the backup
thread does.

Alternatives:
- A server, or a hosted calendar the app pushes entries to: decided against, the app stays local.
- The data inside the HTML: one file per studio, but the page is then cached as a whole; the JSON beside it can be
  fetched past any cache.
- A database connection of the thread's own, polling `data_version` as the backup thread does: blocks a restore's swap.
- File names from the studio's name: readable, but a rename breaks the website's iframe.
- Rounding to the quarter hour: decided against (Stefan), exact minutes.
- Only the break after a bound entry, as the staffing marks: a shooting booked on the website right before an existing
  one would leave the person no break (Stefan chose both sides).

## Amendment: combined calendar and studio names (2026-12-20)

Partly replaced by the next amendment: its split by busy set, "Alle Studios belegt", the joined names and JSON
version 2 are gone; the files `studios.html|json`, the escaping and the short blocks without text stay.

Stefan wants one calendar over all studios beside the per-studio ones, with the studio(s) named on each busy block,
and the per-studio blocks named too.

- **Files.** Besides `studio-<uuid>.html|json`, always `studios.html` and `studios.json` in the same folder (also with
  one studio, or none: then empty). Written only when changed; never removed as stale (that rule matches only
  `studio-<uuid>.*`).
- **The busy times per studio stay as decided above.** The combined calendar is built from the per-studio days.
- **Split by the busy set.** Per day, the busy parts of all studios are cut wherever the set of busy studios changes;
  each piece names its studios in the user's order; touching pieces with the same set are one piece. Examples:
  - S1 10–12, S2 11–13 → 10–11 {S1}, 11–12 {S1, S2}, 12–13 {S2}.
  - Two ending together: S1 10–12, S2 11–12 → 10–11 {S1}, 11–12 {S1, S2}. The mirror, one splitting: S1 10–12, S2
    10–11 → 10–11 {S1, S2}, 11–12 {S1}.
  - Touching, another studio: S1 10–12, S2 12–13 → 10–12 {S1}, 12–13 {S2}.
  - Joining: S1 10–12 and S2 10–12 → 10–12 {S1, S2}.
  - Every studio busy (for example nobody free) → all of them.
  - The per-studio days are cut at midnight already: no piece crosses a day.
- **JSON version 2**, one format for both kinds:
  ```json
  {"version":2,"from":"2026-12-20","until":"2027-12-20","hours":[7,23],
   "studios":["Studio 1","Studio 2"],
   "busy":{"2026-12-21":[["10:00","11:00",[0]],["11:00","12:00",[0,1]]]}}
  ```
  `studios` are the names in the user's order; each part lists the indices of its studios. A studio's own file has
  its one name and every part `[0]`. The names are user text now: written as JSON strings, escaped exactly (`"`, `\`,
  control characters as `\u00XX`, everything else as UTF-8). A renamed studio changes the files, so they are
  rewritten. The page accepts only version 2; HTML and JSON are written in the same run.
- **Label.** "{names} belegt" / "{names} booked", the names joined by the browser's list format (`Intl.ListFormat`,
  conjunction): "Studio 1, Studio 2 und Studio 3"; where the browser has none (Safari before 14.1), joined by hand the
  same way. In `studios.html` a piece naming every studio, when there is more than one, says "Alle Studios belegt" /
  "All studios booked". Text too long for its block is cut with "…"; the whole text is the block's tooltip and, with
  the times, its accessible name. A block shorter than 30 minutes shows no text (half a line would be cut at its
  bottom); its tooltip and accessible name stay. The page writes names as text nodes, never as HTML.
- **Look** as before: grey blocks, no studio colours, no heading.

Alternatives (decided with Stefan):
- Each studio's blocks side by side in a lane of its own: too narrow in the week view (seven days, four lanes).
- Only the times where every studio is busy: the partial occupancy would not show.
- Listing every name where all studios are busy: long, and cut in the week view.

## Amendment: entries, lanes and colours (2026-12-20)

Visitors want to see when *their* studio is free (Stefan). The day view shows each studio in a lane of its own, the
week view uses the studios' colours with a legend, and the page works out the blocks from the entries.

- **Items per studio.** The rule's input and filters stay (requested, cancelled and archived bookings left out). Each
  entry of a studio is one item: a bound entry (role Binds) from its break before (none on a start that took a break)
  until its person is free (ADR 0018, hand-over included); every other entry over its own time. Each "nobody free"
  span (the bound person spans number at least the people working) is one item **in every studio**, in that studio's
  colour. Items are not merged; they are cut to the range and split at Berlin midnights with the DST hull, one item
  per day part.
- **Examples** (break 30): N = 1, A bound 10–12 in S1 → S1 items 09:30–12:30 (A) and 09:30–12:30 (nobody free), every
  other studio 09:30–12:30. N = 2, A 10–12 in S1 and B 13–14 in S2 (other bookings) → S1 09:30–12:30, S2 12:30–14:30,
  no nobody-free item. Hand-over, N = 1: E 10–12 in S1, F 12:10–13:00 in S2, same booking → S1 09:30–12:10 (E), S2
  12:10–13:30 (F), every studio 09:30–13:30 (nobody free). Rentals in S1 10–12 and 12–14 → two items. A marker 10–12 in
  S1 → the item 10–12 and nothing else. Bound 23:00–23:45 → 22:30–24:00 on the first day, 00:00–00:15 on the next.
- **The page merges within a lane:** items of one studio that share an instant are one block (one inside another, or a
  chain of overlaps, too); items that only touch stay two blocks, with a hairline gap. Studios never merge.
- **JSON version 3**, both kinds; a studio's own file has its one studio and index 0 everywhere:
  ```json
  {"version":3,"from":"2026-12-20","until":"2027-12-20","hours":[10,22],
   "studios":[{"name":"Studio 1","color":"#ff9500","text":"#000000"},{"name":"Studio 2","color":"#007aff","text":"#ffffff"}],
   "busy":{"2026-12-21":[["09:30","12:30",0],["09:30","12:30",1],["12:30","14:00",0]]}}
  ```
  The colour is the app's light studio fill, the text colour black or white by the APCA mark (ADR 0021). Names are
  escaped as before. Items of a day are sorted by start, then studio. The page accepts only version 3.
- **Day view:** the day is split into one lane per studio, in the user's order. In `studios.html` each lane has a small
  header with a coloured dot and the name (cut with "…"). Blocks in the studio's colour and text colour, "{Studio}
  belegt" / "{Studio} booked" (cut with "…", no text under 30 minutes).
- **Week view:** `studios.html` has thin lanes per studio in every day, same order, coloured blocks **without text**. A
  studio's own calendar has one lane and text as in the day view.
- **Lane tint:** every lane's background is a faint tint of its studio's colour, so free time reads as that studio's;
  the shading of the past and of days without data lies above it.
- **Legend** at the bottom: a swatch and the name of each studio (one in a studio's own calendar).
- **Tooltip and tap:** every block's tooltip and accessible name is "{Studio} belegt 09:30–12:30". A tap or click on a
  block shows that text in a line under the toolbar until the next tap on a block, a tap elsewhere in the grid or a
  navigation. The times are the block's **real** times (Stefan, 2026-12-20): the page merges a studio's items before it
  cuts them to the window and, today, to now; a block drawn from 10:00 says "09:30–12:30" when it starts at 09:30. A
  block left with nothing to draw after the cut is not drawn. The short-block rule counts the drawn length.

Alternatives (decided with Stefan):
- Merged busy time per studio in the JSON: less revealing, but Stefan wants the entries, and the page to do the layout.
- Entry and its breaks as separate items, the breaks drawn lighter: visitors would wonder why that time is blocked.
- "Nobody free" as a grey block of its own across all lanes: kept in each studio's colour instead.
- Week view blocks at full width, overlaps stacked: positions would change from day to day.
- No lane headers or no tint: a free studio could not be told apart.

## Amendment: subscribable calendars (iCalendar) (2026-12-20)

Partly replaced by the amendment "entry types in the subscriptions": the merged events, the items with their breaks and
"nobody free", the cut to the range, the `SUMMARY` "<name> belegt", the `UID` of entries with the same times (now `-2`,
`-3`) and the anonymity of the `.ics` files. The alternative "No merging", listed here as rejected, is now the decision.

**Why.** The staff want the free times on their iPhones: when someone calls while they are out, and as part of their
own schedule. Regular customers can use it too, as a bonus. The data is the public, anonymised one; a detailed private
feed would need a server, which this app does not have.

**Decisions** (with Stefan):
- **Files.** Every run writes, beside the JSON and HTML, `studio-<uuid>.ics` per studio and always `studios.ics` for
  all studios (also with one studio or none). They follow the existing rules: written only when their bytes changed
  (temp file, rename), counted in `Written.changed`; a stale `studio-<uuid>.ics` of a removed studio and the temp files
  `.studio-<uuid>.ics.tmp` and `.studios.ics.tmp` are removed; `studios.ics` is never stale; a symlink or folder with a
  file's name stops the run with `NotAFile`. Nothing else in the folder is touched.
- **Format.** iCalendar (RFC 5545), every line ending in CRLF. A content line over 75 octets is folded (CRLF and a
  space, which counts in the 75; never inside a UTF-8 character). TEXT values (`SUMMARY`, `NAME`, `X-WR-CALNAME`)
  escape `\`, `;`, `,` and a newline (`\r\n` counts as one) and drop every other control character.
- **Content.** Header: `VERSION:2.0`, `PRODID:-//OH3 Studios//OH3 Studio Manager//DE`, `CALSCALE:GREGORIAN`,
  `METHOD:PUBLISH`, `NAME` and `X-WR-CALNAME` (the studio's name), `X-WR-TIMEZONE:Europe/Berlin`,
  `REFRESH-INTERVAL;VALUE=DURATION:PT5M`, `X-PUBLISHED-TTL:PT5M`, and per studio `X-APPLE-CALENDAR-COLOR` (the studio's
  colour as given). The 5-minute refresh is only a hint: Apple lets the user choose, Google ignores it. Each event has
  `UID`, `DTSTAMP`, `DTSTART`, `DTEND`, `SUMMARY` "<name> belegt" (German only), `TRANSP:TRANSPARENT` and
  `CLASS:PUBLIC`. There is no VTIMEZONE: all times are UTC (`YYYYMMDDTHHMMSSZ`). An empty calendar is the header and
  `END:VCALENDAR`.
- **Events are the merged items.** A studio's items that share an instant (`next.start < current.end`) become one
  event from the earliest start to the latest end, chains too; identical items become one; items that only touch stay
  two events. Studios never merge. Examples (Berlin times): 09:30-12:30 twice (a bound entry's own item and the
  "nobody free" item) give one event; 10-12 and 11-12, or 10-12 and 10-11, give 10-12; the chain 10-11, 10:30-12 and
  11:30-13 gives 10-13; 10-12 and 12-14 stay two. Nothing is cut further: not at midnight, not to the page's 10-22
  window, not to now. The items arrive already cut to the range by the rule, from `StudioCalendar.items` (the rule's
  items, not merged). An item from 22:30 to 00:15 is one event; on the spring-forward day, 01:30 to 03:30 is one real
  hour, `20270328T003000Z`-`20270328T013000Z`.
- **Order.** By start, then end; in `studios.ics` by start, then the studio's position, then end.
- **Deterministic.** No clock, no randomness: `DTSTAMP` is Berlin midnight of the first day of the range, in UTC, the
  same in every event; `UID` is `<file stem>-<DTSTART>-<DTEND>@oh3-studio-manager`, so two runs on the same data give
  the same bytes and nothing is rewritten.
- **`studios.ics`** is named "Alle Studios" (`NAME` and `X-WR-CALNAME`), has no colour line (one colour for all
  studios would be wrong), holds every studio's events each with its own studio's `SUMMARY`, and its UIDs read
  `studios-<studio uuid>-<start>-<end>@oh3-studio-manager`, which keeps them apart from the per-studio ones.
- **Transparent.** Events are `TRANSPARENT`: a subscriber's own free/busy is not blocked by the studio's bookings; the
  events are information.
- The upload stays a later step (built since: ADR 0027).

Alternatives (decided with Stefan):
- The `icalendar` crate: active and widely used, but it needs chrono and uuid v4, and it silently adds `DTSTAMP=now`
  and a random UID, which would rewrite the files on every run.
- Merging touching items too: a booking followed by another would read as one long block.
- No merging (overlapping events side by side): the "nobody free" items would double every bound entry.
- English or bilingual titles: the studio's customers and staff read German.
- Opaque events: the studio's bookings would block the subscriber's own time.
- Apple's colour in the combined file: no single colour stands for all studios.

## Amendment: made at exit when a change is pending (2026-12-20)

With the upload (ADR 0027, "At exit"), the files are made at exit too when a change still waits for its 3 minutes or a
`Due` for its answer, also with the upload off: a change made right before closing reaches the local files, and the
server when the upload is on. The data is read from the storage worker, which still runs then: the website's exit
comes first in `Drop for OH3App`, the backups' after it. Making and uploading together take at most 15 s; nothing
pending, nothing happens. This replaces "Not at exit" in "When it generates".

## Amendment: rest days (2026-12-22)

The studio's closed weekdays are blocked on the website. Decision, worked cases and reasons: ADR 0028; this is what
changes here. From the generation day on, within `from..until`:

- **JSON.** Still version 3, with one field more, `"rest":[0,6]` (the selected weekdays, 0 = Monday, ascending; `[]`
  for none, always written) between `"hours"` and `"studios"`. In `busy` a rest day holds exactly one
  `["00:00","24:00",i]` per studio `i`, so that a page cached with the old script shows the day as booked.
- **Page.** A rest day is one neutral grey block over all lanes and the hours window, "Ruhetag" / "Closed", today cut
  at now; no studio's block is drawn. A missing `rest` counts as none, a malformed one refuses the file.
- **`.ics`.** Every file has, before the timed events, one transparent all-day event "Ruhetag" per rest day (once, also
  in `studios.ics`), `UID` `<stem>-rest-<YYYYMMDD>@oh3-studio-manager`. The studios' own events stay (since "entry
  types in the subscriptions" one per entry).
- **The rule** (the items) does not change: `oh3_core::close_rest_days` replaces what a rest day holds afterwards.

## Amendment: entry types in the subscriptions (2026-12-22)

**Why.** The staff want to see what is going on in the studios, not only that they are busy. A type's name is no
customer data. Decided by Stefan.

**Decisions.**
- **One event per calendar entry**, never merged: overlapping, touching and identical entries stay separate events.
- **`SUMMARY`** is `<studio>: <type>` ("Studio 1: Fotoshooting"), `<studio> belegt` without a type. A type id that is
  not in the list of types counts as no type. Studio and type name are escaped.
- **The entry's real times.** No break before or after, no hand-over, no person rule; "nobody free" is not exported.
- **Which entries.** Every website entry (see "Which entries") that overlaps Berlin midnight of the first day .. the
  midnight after the last. Its times are not cut: an entry from yesterday 22:00 to today 01:00 keeps 22:00. One that
  ends exactly at the range's start or starts exactly at its end is out.
- **`UID`** `<stem>-<start>-<end>@oh3-studio-manager` as before. Of a studio's entries with the same start and end, the
  second gets `<stem>-<start>-<end>-2@…`, the third `-3`, and so on, in entry id order; counted per studio, also in
  `studios.ics`. No entry id reaches a file (a UUID v7 reveals when it was made), nor do customer, booking, title or
  note.
- **Order.** By start, then end, then entry id; in `studios.ics` by start, studio position, end, then entry id.
- **Unchanged.** The JSON and the HTML; the header, colour, `DTSTAMP`, `TRANSP`, `CLASS`; the rest days' all-day
  events; bookings on rest days stay; the same data gives the same bytes.
- **Code.** `oh3_core::studio_entries` picks and orders the entries (`StudioCalendar.entries`), `ics.rs` writes one
  event each. The page's `days` still come from the items of `oh3_core::availability`.

**Worked cases** (one person working, a break of 30 minutes, S1 and S2 two studios):

| Entries | Events |
|---|---|
| Fotoshooting (binds) 10-12 in S1 | S1: "Studio 1: Fotoshooting" 10-12; S2: nothing |
| Fotoshooting 10-12 and Mietstudio 11-13 in S1 | two events, 10-12 and 11-13 |
| 10-12 and 12-14 in S1 | two events |
| two entries 10-12 in S1 | two events, the second's `UID` has `-2` |
| no type, 10-12 in S1 | "Studio 1 belegt" 10-12 |
| 22:30 to 00:15 the next day | one event, not split |
| a shooting of a requested or cancelled booking | nothing |

**Accepted consequences.**
- The subscription no longer shows when a studio can be booked: a slot can look free although a break or a missing
  team member blocks it. The website page and the app are the reference.
- The files are public, so type names are readable by anyone with the address, and the app gives no hint of that.

Alternatives (decided against):
- Merged events that list their types.
- Breaks inside the event, or as events of their own.
- "Nobody free" as events.

## Consequences

- The upload (a later step) has the files ready and can compare them; it needs its own ADR (network, `safety.md`):
  ADR 0027.
- A calendar not regenerated for a long time shows a shrinking horizon; the date change at midnight regenerates while
  the app runs.
- With one person working, every shooting blocks every studio for its time and a break on each side.
- Node is needed to run the page's tests (`node --test`), in the sandbox and on CI.
