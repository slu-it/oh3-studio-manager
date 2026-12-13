# Calendar

The Overview shows a combined calendar of all studios; each studio's page shows that studio's calendar. Day and week
views, read-only so far: a click on a block or on New booking is reported (`CalendarAction`) but not handled yet. Time
rules (Berlin wall clock, quarters, DST) are in ADR 0013; the bookings come from the storage worker's watch (ADR 0008).

## Behaviour
- **Pages:** the Overview: its header "Übersicht"/"Overview", below it the toolbar, below that the grid filling the
  rest of the content area. A studio's page: its header (name, Edit, Delete) unchanged, then toolbar and grid with
  only that studio's bookings. Both pages share one calendar state: switching pages keeps the date and the mode.
- **Toolbar** (one row at the default window size, wrapping when narrower; every target at least 44 × 44 pt):
  "Heute"/"Today" · ‹ ("Zurück"/"Previous") · › ("Weiter"/"Next") · the range label · a segmented control "Tag"/"Day"
  | "Woche"/"Week" · zoom − ("Verkleinern"/"Zoom out") and + ("Vergrößern"/"Zoom in") as icon buttons · right-aligned
  "Neuer Termin"/"New booking" (plus icon and text; disabled without studios). The icon buttons carry their names for
  screen readers. To fit one row at 1200 × 800 with the longest day label ("Donnerstag, 30. September 2027") the toolbar
  is tighter than a page: 8 pt between controls, 10 pt button padding, 2 pt between ‹ and ›, a 150-pt mode control.
- **Range label** (24 hours, British English, written from `calendar.*` keys, no locale library): Day "Montag, 14.
  Dezember 2026" / "Monday 14 December 2026"; Week "KW 51 · 14.–20. Dez. 2026" / "Week 51 · 14–20 Dec 2026", across
  months "KW 49 · 30. Nov. – 6. Dez. 2026" / "Week 49 · 30 Nov – 6 Dec 2026", across years "KW 53 · 28. Dez. 2026 –
  3. Jan. 2027" / "Week 53 · 28 Dec 2026 – 3 Jan 2027" (ISO week of the Monday). German short months: Jan., Feb.,
  März, Apr., Mai, Juni, Juli, Aug., Sept., Okt., Nov., Dez.
- **Navigation:** ‹ and › move a day or a week, Today goes back to today, the mode control switches Day and Week
  keeping the date. Every start shows today; a stored Month shows the Week until the month view exists.
- **Grid:** one scroll area (both directions); the header row stays at the top and the time axis ("00:00" to "23:00"
  at the hour lines, the first below its line) at the left while the body scrolls under them. The content is 24 hours
  tall; the hour height is the body's height divided by the zoom's hours.
  - Columns: a studio's Day: one; Week: seven (Monday to Sunday), sharing the width equally. The combined Day: one
    column per studio in sidebar order, each at least 120 pt wide; when they do not fit, the content scrolls sideways
    under the time axis. The combined Week: seven day columns, each with all studios' bookings.
  - Header cells: the day, "Mo 14.12." / "Mon 14 Dec" (in the Day view of a studio too: the long label is in the
    toolbar); in the combined Day the studio's colour dot (10 pt) and name, truncated with "…". Today's day cell is in
    the accent colour (`visuals.hyperlink_color`). Each cell is a label for screen readers.
  - Hour lines (`widgets.noninteractive.bg_stroke`), half-hour lines at half opacity, a line between columns.
  - Core hours 10:00–22:00 (`CORE_HOURS`) unshaded; before and after, the panel colour moved 4 % toward the text colour
    (`style::off_hours_fill`).
  - Now line: in today's column(s), a 2-pt line in the destructive red at the current Berlin minute with an 8-pt dot at
    the column's left end. While a calendar is shown the app repaints at the next full minute.
- **Scroll and zoom:** the default zoom shows 14 hours, 09:00 to 23:00. The grid scrolls to 09:00 at the top (within
  the scroll range) on the first frame after opening the page, a change of date, mode or page; never on a plain
  repaint. Zoom −/+ show 25 % more or 20 % fewer hours (3 to 24) and keep the hour in the middle of the body where it
  was, as far as the scroll range allows; the new offset is set one frame after the zoom, because the scroll area
  bounds an offset by the previous frame's content height and would spring back from a taller one.
- **Blocks:** per column and day, the bookings of the column's studio (combined Week: all studios) clipped to the day (a
  booking across midnight is a block up to 24:00 in one column and one from 00:00 in the next, each named with its day's
  part; a zero-length part is drawn a minute long), side by side where they overlap (`lanes`), each the lane's share of
  the column inset 1 pt, corners 4 pt, filled in the studio's colour; text in black or white, whichever contrasts more
  (ADR 0012): the type's name (small, only for a known type), the title, else the customer's name, else nothing, then
  "10:00–12:00" (small) if it fits whole; each line truncated, all clipped to the block. A striped type adds 45° stripes
  8 pt apart and 3 pt wide in the fill moved 40 % away from the text colour (toward white under black text, so text over
  a stripe contrasts at least as much as over the fill), clipped to the block shrunk by r·(1−1/√2) + 1.5 pt so no stripe
  leaves the rounded corners. Bookings of unknown studios are not drawn. Each block is its own button: "Shooting,
  10:00–12:00, Studio A, Event" (main text, else "Termin"/"Booking"; the type only when typed); a click reports
  `OpenBooking`; a focused block gets the selection stroke.
- **No studios:** the grid without bookings and the hint "Lege zuerst ein Studio an"/"Add a studio first" centred in
  the body; New booking disabled.
- **Watch:** every frame the shown page reports the range of its days; the app watches it (`OH3App::watch`, only a
  change is sent). Bookings for a new range arrive a frame or more later; the grid is empty meanwhile.

## Persistence
`settings.ron` keys `calendar_mode` (`day|week|month`, `CalendarMode::key`) and `calendar_hours` (the hours as a
decimal number, "14", "11.2"); missing or unknown values give Week and 14 (`configuration.md`). The date is not stored.

## Key bindings
None of its own yet: Tab moves through the toolbar and the blocks, Space/Enter activates the focused one (egui's). A
block that gains the focus scrolls into view below the header row and right of the time axis (which cover the viewport's
edges, so `style::keep_focus_in_view` would leave it under them).

## Code
`crates/oh3-app/src/calendar/`: `mod.rs` (`State`, `show`, `Scope`, `CalendarData`, `CalendarOutput`, `CalendarAction`,
`until_next_minute`), `toolbar.rs`, `format.rs` (labels), `grid.rs` (geometry as pure functions: `Geometry`, `columns`,
`column_bookings`, offsets; painting with the sticky header row and axis; header cells out of view keep their
screen-reader name and are not laid out; axis labels out of view are not painted), `block.rs` (text, name, stripes,
painting); tests in `calendar/tests.rs`, `calendar/tests/` (grid, blocks, app wiring) and
`calendar/{format,grid,block}/tests.rs`; window test `crates/oh3-app/tests/window_calendar.rs`. Wiring: `app.rs`
(`clock`, the calendar state) and `app/calendar_wiring.rs` (the state from settings and clock, the watch, saving mode
and zoom), `pages/{overview,mod}.rs` (`PageContext::{calendar, now, calendar_output}`), sizes in `style.rs`, strings
`calendar.*` in `crates/oh3-app/locales/app.toml`. Core: `oh3_core::{CalendarView, HourSpan, lanes, clip_to_day, local,
iso_week}`.
