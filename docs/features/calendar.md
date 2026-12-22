# Calendar

The Overview shows a combined calendar of all studios; each studio's page shows that studio's calendar, and a booking's
page the day of all studios around its entries ("On a booking's page" below). Day, week and
month views. Entries are created, edited and deleted in the entry sheet, and moved and resized by dragging (both
below). Time rules (Berlin wall clock, quarters, DST) are in ADR 0013; the entries come from the storage worker's watch (ADR 0008),
which leaves out those of cancelled and archived bookings (ADR 0014). While that list is still to come, or if reading it
fails, `Directory::shows(link, page)` leaves a cancelled booking's out of the columns, the month, the overlap warning and
a drag in progress, which ends; only the calendar on that booking's own page (`CalendarData::booking`) draws them. An entry can be part of a booking: what that changes is in
the sheet, the blocks and chips, and the dragging below.

## Behaviour
- **Pages:** the Overview: its header "Übersicht"/"Overview", below it the toolbar, below that the grid filling the
  rest of the content area, which shares the window's width with the to-do panel at its right (280 pt,
  69 pt collapsed; [to-do panel](todo-panel.md)). A studio's page: its header (name, Edit, Delete) unchanged, then toolbar and grid with
  only that studio's entries. The Overview and the studio pages each keep their own mode and zoom (all studio pages
  share one set; first start: Overview Day, studios Week); the date is shared: switching pages keeps the day (the app
  copies the shown calendar's date to the other one after each frame). Opening a page scrolls to 9:00 and ends a
  press on the page left, also when its mode and date are as it left them (the app calls `State::hidden()` on every
  calendar a frame did not draw). Each page has its own scroll area memory. The studio filter stays the Overview's.
- **Toolbar** (one row at the default window size on a studio's page; every target at least 44 × 44 pt). Left group at the left edge:
  "Heute"/"Today" · ‹ ("Zurück"/"Previous") · › ("Weiter"/"Next") · a segmented control "Tag"/"Day" | "Woche"/"Week" |
  "Monat"/"Month". Right group at the right edge: zoom − ("Verkleinern"/"Zoom out") and + ("Vergrößern"/"Zoom in") as
  icon buttons · "Neuer Eintrag"/"New entry" (plus icon and text; disabled without studios). The range label is
  centred in the space between the groups, so a change of mode or date moves no button and not the label's centre.
  Tab order follows the picture: Today … Month, label, −, +, New entry. The right group's width is measured from
  its texts and paddings before anything is drawn (no last-frame width), the groups and the label are drawn into
  computed rects in that order. When the space between the groups is smaller than `toolbar::LABEL_ROOM` (260 pt: the
  smallest round width holding every label of two years in both languages, the longest 250.8 pt) plus 6 pt on both
  sides, the label gets a row of its own below the buttons, centred in the width; the buttons wrap as needed and New
  entry stays at the right. The choice depends on the window and the language only, never on the label, the mode or
  the date. At 1200 × 800 a studio's page has 872 pt of content, the left group is 357 pt, the right 240 pt (German):
  274 pt free. The Overview shares the width with the [to-do panel](todo-panel.md) (measured in the real
  app, 1200 × 800, German): with the panel open, row 1 holds Heute ‹ › at the left and −, +, Neuer Eintrag at the
  right, row 2 Tag/Woche/Monat, the range label a row of its own below; with the panel collapsed to its strip, the
  buttons are one row and the label a row of its own. At 800 × 500 with the panel open the page keeps about 240 pt and
  its toolbar is clipped at the left edge ("Heute" and ‹ cut off); collapsed it wraps without clipping. The user
  collapses the panel by hand in a narrow window, it never collapses by itself (ADR 0017). The icon
  buttons carry their names for screen readers. To fit one row at 1200 × 800 on a studio's page with the longest day label ("Donnerstag, 30. September 2027") the toolbar
  is tighter than a page: 6 pt between controls, 8 pt button padding, 2 pt between ‹ and ›. The mode control is sized from
  its measured labels (`segmented::show_fitted`: equal segments, each the widest label plus 6 pt either side), so no
  label is ever cut ("Woche"/"Monat" and "Week"/"Month" were at a fixed 60 pt a segment).
  On a rest day in the Day view of all studios the range label reads "Montag, 14. Dezember 2026 · Ruhetag"/"Monday 14
  December 2026 · Rest day". Where that does not fit (between the two groups less the spacing in one row, else in the
  label's own row) only the date shows and "Ruhetag" is its hover text; the rows and buttons are the same as on any other
  day. The button's name for screen readers always says it. In the Week and Month view and on a studio's page the header
  or cell says it instead.
- **Range label** (24 hours, British English, written from `calendar.*` keys, no locale library): Day "Montag, 14.
  Dezember 2026" / "Monday 14 December 2026"; Week "KW 51 · 14.–20. Dez. 2026" / "Week 51 · 14–20 Dec 2026", across
  months "KW 49 · 30. Nov. – 6. Dez. 2026" / "Week 49 · 30 Nov – 6 Dec 2026", across years "KW 53 · 28. Dez. –
  3. Jan. 2027" / "Week 53 · 28 Dec – 3 Jan 2027" (the year once, at the end, so the longest week label still fits
  the toolbar's one row; ISO week of the Monday); Month "Dezember 2026" / "December
  2026" (`calendar.month_label`, the full month names). German short months: Jan., Feb.,
  März, Apr., Mai, Juni, Juli, Aug., Sept., Okt., Nov., Dez.
- **Navigation:** ‹ and › move a day, a week or a month (`CalendarView::prev/next`), Today goes back to today, the
  mode control switches Day, Week and Month keeping the date. Every start shows today; a stored `overview_mode =
  "month"` opens the Overview in the Month.
- **Grid:** one scroll area (both directions); the header row stays at the top and the time axis ("00:00" to "23:00"
  centred on the hour lines) at the left while the body scrolls under them. The content is 24 hours tall plus an edge
  (`style::DAY_EDGE`, 8 pt: half a Small text row rounded up) above 00:00 and below 24:00, so the axis label at the
  body's edge shows whole (at the default zoom 09:00 and 23:00 lie one edge inside the body); the hour height is the
  body's height less the two edges divided by the zoom's hours. The edges are plain panel, shaded like the hour next to
  them, with no lines.
  - Columns: a studio's Day: one; Week: seven (Monday to Sunday), sharing the width equally. The combined Day: one
    column per studio in sidebar order, each at least 120 pt wide; when they do not fit, the content scrolls sideways
    under the time axis. The combined Week: seven day columns, each with all studios' entries.
  - Header cells: the day, "Mo 14.12." / "Mon 14 Dec" (in the Day view of a studio too: the long label is in the
    toolbar); in the combined Day the studio's colour dot (10 pt) and name, truncated with "…". Today's day cell is in
    the accent colour (`visuals.hyperlink_color`). Each cell is a label for screen readers. Today is marked by that
    header colour and the now line, not by a tinted column.
  - Rest days (ADR 0028; `RestDays::applies`, today and later only, none while the planning is unknown): the whole
    column of a rest day, edges included, gets the same shade as the hours outside the core hours, once (no night bands
    on top). Its header cell of a day (week view, a studio's own day view) has a small weak "Ruhetag"/"Rest day": one
    `TEXT_GAP` after the date where it fits whole there in every rest day's cell of the row; else on a second line under
    the date, left-aligned with it, the pair centred in the header row (its height stays), where the label alone fits the
    column less a `TEXT_GAP` on each side; else none. The date is cut as on any other day. The combined Day's studio
    headers have no label. Screen readers get "Mo 14.12., Ruhetag" either way. Entries, the now line, clicks and drags
    work as on other days.
  - Hour lines (`widgets.noninteractive.bg_stroke`), half-hour lines at half opacity, a line between columns.
  - Core hours 10:00–22:00 (`CORE_HOURS`) unshaded; before and after, a shade per theme (`style::off_hours_fill`): dark, the
    panel colour a third of the way toward black (27 becomes 18, nine grey levels: night reads as night, darker than the
    panel and unlike the lighter sidebar); light, the panel colour 4 % toward the text colour.
  - Now line: in today's column(s), a 2-pt line in the destructive red at the current Berlin minute with an 8-pt dot at
    the column's left end. While a calendar is shown the app repaints at the next full minute.
- **Scroll and zoom:** the default zoom shows 14 hours, 09:00 to 23:00, with 09:00's line one edge (8 pt) below the top of the
  body and 23:00's one edge above its bottom. The grid scrolls to 09:00 at the top (within
  the scroll range) on the first frame after opening the page, a change of date, mode or page; never on a plain
  repaint. Zoom −/+ show 25 % more or 20 % fewer hours (3 to 24) and keep the hour in the middle of the body where it
  was, as far as the scroll range allows; the new offset is set one frame after the zoom, because the scroll area
  bounds an offset by the previous frame's content height and would spring back from a taller one. The same holds when
  the hour height changes for another reason (the filter row above the grid, another page, a resize): a pending target
  (top hour, centre) waits one frame. Without one, the hour at the top of the body stays there in every frame of the
  change (`State::keep_hour`), as far as the scroll range allows.
- **Low window:** an hour is at least 18 pt high (oh3-calendar's `style.rs` `MIN_HOUR_HEIGHT`, its axis label's row), so
  in a low window the
  body shows fewer hours than the stored zoom and scrolls. Zooming starts from the hours that show and stops where an
  hour is at its lowest (`State::zoomed`), so every step is seen; the stored zoom stays until a step changes it.
- **Month view:** below the toolbar a weekday header row (Mo…So / Mon…Sun, labels for screen readers) and the 42 days
  of `CalendarView::days()` (six weeks from the Monday on or before the 1st) in a vertically scrolling area, seven
  columns of equal width. The rows share the body height by the month zoom: `MonthWeeks` weeks fill it (default 6 =
  the whole grid; fewer = taller rows, the grid scrolls). A cell: a button of its own named "<long day label>, <n>
  Einträge" / "<…>, <n> entries" (0: "keine Einträge" / "no entries"; 1: "1 Eintrag" / "1 entry"); the day
  number top left in a 24-pt slot (days of other months in `weak_text_color`; today as the number in
  `selection.stroke` colour on a circle filled `selection.bg_fill`); below it chips, one per entry touching the day
  (`clip_to_day`), sorted by start on that day, then studio sidebar order, then id. A chip: 20 pt tall, 4-pt corners,
  the studio colour, "10:00 Title" (a block's main text; just the time without one; the start is the day's part's) in
  `contrast_mark` (ADR 0021), small, truncated with "…", before it the icon of its booking's status (see Blocks), its type's pattern drawn as on blocks (`Look::paint`); a
  button named like a block ("Titel/Kunde/Eintrag, 10:00–12:00, Studio, Eintragsart, Buchung bestätigt"). When not all fit, as many as leave one line free are drawn
  and the last line is "+N weitere" / "+N more" in the accent colour (`month::fit`; chips not drawn are not buttons).
  In a cell too short for any chip line, "+N weitere" is right-aligned in the number row instead. Where the words do not
  fit the line, "+N" alone is drawn (screen readers still get the whole text).
  A chip of an entry with a staffing conflict on its day has a 4-pt red or amber tape stripe on its left edge (its text starts right of it) and ", Personalkonflikt" at the end
  of its name, from today on ([staffing conflicts](staffing-conflicts.md)).
  A click on a chip reports `OpenEntry`; a click on the cell's free area or on "+N" opens the Day view of that date
  (the day view then scrolls to 09:00 as for any change of date). A studio's page shows only its studio's chips. Pure
  geometry and ordering in `crates/oh3-calendar/src/month.rs`: `row_height`, `cell_rect`, `capacity`, `fit`,
  `sort_chips`,
  `is_other_month`. Another month, mode or scope shows the month from its top again (the scroll target `note_shown`
  sets tells the month's scroll area).
  A rest day's cell, also of a neighbouring month, is shaded like the hours outside the core hours, with border, focus
  ring, number, chips and "+N" over it; a small weak "Ruhetag"/"Rest day" stands right of the day number, right-aligned,
  only where it fits whole and "+N" does not stand in that row. The cell's name ends ", Ruhetag" either way.
- **Zoom gestures:** while the pointer is over the grid area (`rect_contains_pointer`, so not the toolbar, the filter
  row, or a sheet or dialog laid over it), `zoom_delta()` ≠ 1 zooms: a trackpad pinch (`Event::Zoom`), Cmd/Ctrl + scroll
  (egui turns it into zoom only; the grid does not scroll with it), two-finger touch. Day and week:
  `HourSpan::scaled(delta)` around the hour under the pointer. In each frame of the gesture the offset that keeps the
  hour is set at once, as far as the last frame's scroll range reaches, and again in the next frame for the rest (a zoom
  out near the top or the bottom of the day cannot keep the hour where the scroll range ends). Month: the factors of a
  run of frames are multiplied; each 1.25 steps a week fewer, each 0.8 a week more; a frame without zoom, or one with
  the pointer outside the body, starts a new gesture. Zoom changes no range, so the watch is untouched.
- **Studio filter (Overview only):** under the toolbar a row of chips that wraps, one per studio in sidebar order: a
  colour dot and the name; selected = pill filled `widgets.inactive.weak_bg_fill` with a filled dot and normal text,
  deselected = outline only, hollow dot, weak text. 44 pt tall. Each is a toggle (`Role::CheckBox`, named by the studio)
  and a tap flips it. All are selected at every start; the hidden set is in the calendar `State`, not stored. A studio
  added later is visible; ids of deleted studios are dropped. A hidden studio's column leaves the combined Day view,
  its entries leave the Week and the Month. With every studio hidden the grid says "Keine Studios ausgewählt" / "No
  studios selected". A studio's page has no chips. "Im Kalender zeigen" on a booking's page and a click on an entry of a
  customer's page show the studios concerned again (`State::show_studios`).
- **Blocks:** per column and day, the entries of the column's studio (combined Week: all studios) clipped to the day (an
  entry across midnight is a block up to 24:00 in one column and one from 00:00 in the next, each named with its day's
  part; a zero-length part is drawn a minute long), side by side where they overlap (`lanes`), each the lane's share of
  the column inset 1 pt, corners 4 pt, filled in the studio's colour; text in black or white by APCA contrast (ADR 0021: white on red, blue, purple, pink and the light teal, black on the
  others): the type's name (small, only for a known type), the main text, then "10:00–12:00" (small) if it fits whole,
  then the notes (`block::notes`): the entry's, the booking's, the customer's (a deleted one's too), each small, wrapped to
  the line's width and in the same colour, 3 pt (`NOTE_GAP`) below the line before; a note is drawn only whole, the first
  that does not fit ends them (a shorter one after it is not drawn), none without the time; empty ones are left out. Month
  chips and the accessible name do not have them.
  The main text (`block::main_text`) is the title, else the booking's title, else the name of the customer the entry is for
  (its own, or its booking's), a deleted one with the mark at its end as everywhere ("Anna Weber (gelöscht)"/"(deleted)"; a line
  too short for it cuts the mark first), else nothing; each line truncated, all clipped to the block. The type's pattern (ADR 0015, `type_patterns.rs`) is drawn in
  the fill moved 20 % away from the text colour (toward white under black text, so text over the pattern contrasts at
  least as much as over the fill): stripes rising at 45°, 8 pt apart (measured across them) and 3 pt wide; reverse
  stripes falling the same way; wide stripes rising, 16 pt apart and 7 pt wide; dots of radius 1.75 pt on a hex grid, 8 pt
  apart in a row, rows 8·0.866 pt apart, every second row moved right by 4 pt, the first dot's centre at the clip's
  top left; plain has none. Lines are clipped to the block shrunk by r·(1−1/√2) plus half their width (1.5 or 3.5 pt);
  the dots' centres lie within the block shrunk by r·(1−1/√2) plus the dot's radius, and a dot is cut only by the block
  shrunk by r·(1−1/√2), so a dot is whole and nothing leaves the rounded corners. Only the part of a block the screen
  shows is worked out (`dots_within`; the grid stays anchored at the clip's top left). Entries of unknown studios are not drawn. Each block is its own button: "Shooting,
  10:00–12:00, Studio A, Event" (main text, else "Eintrag"/"Entry"; the type only when typed); a click reports
  `OpenEntry`; a focused block gets the selection stroke. Where entries need more team members than work, or an entry needs somebody free and nobody is, from today on,
  blocks carry amber and red bars, a hover text naming the other entries and ", Personalkonflikt" / ", staffing conflict"
  at the end of their name ([staffing conflicts](staffing-conflicts.md)).
- **Of a booking** (blocks and chips; the preview while dragging takes only their `block::Look`): the status of the
  booking as its icon (`booking_status.rs`) in the text's colour: at a block's top right at one and a half times the small text's size,
  so it reads at a glance, with the lines that start beside it (the first two) cut before it; where that would leave one
  of those lines nothing but the "…", or the block is too low for it (half an hour at the default zoom), at three
  quarters of the small text's size beside the first line alone (`BLOCK_ICON_SIZES`, `block::choose`); on a chip, one line of small text,
  before the time at the small size. Left out where the line has no room for it and one character (with the "…" that says
  it is cut), or the block is too low even for the small one. Where a block is so narrow that nothing but the "…" is left of its first line (four entries side by
  side in the Week; decided by the text as egui cuts it, which leaves the first character a little later than its width would
  allow), the icon stands alone in the middle of its top, instead of all text, if it fits (`block::Place`);
  chips and entries without a known booking keep their text. The status ends the accessible name: "…, Buchung bestätigt"/"…, booking confirmed". An entry of
  a **requested** booking is paler: the studio's colour at 45 % over the panel's (an opaque mix, the same over the shaded
  hours), a 1.5 pt outline in the full colour inside the edge, text and icon in the theme's strongest text colour
  (`strong_text_color`: white, or black in the light theme; its normal text colour has under 4.5:1 on these fills), the
  type's pattern as above, moved away from that text colour. An entry of a **cancelled** booking, drawn only on the booking's page, has the studio's
  colour at 60 % over the panel's, black or white text (`contrast_mark` of the full colour, ADR 0021), and a dashed outline in the full colour (5 pt dashes, 4 pt gaps). All other statuses look like an entry on its own. An entry whose booking the
  app does not know (its list is still to come) is drawn as one on its own, without a customer.
- **On a booking's page** (`Scope::Booking`, with `CalendarData::booking`): the Day of the booking's date with a column per studio,
  and above it only the zoom, at the right edge: no date navigation, no mode, no filter, no New entry (the page has one).
  - The booking's own entries look as everywhere; all others stand behind them: every part of their look (fill,
    pattern, outline) is mixed with the panel at 25 % (`BEHIND_OPACITY`), opaque, so no hour line runs through. Their
    text and status icon are greyed too, so that they do not read as the booking's: black or white (by APCA, ADR 0021), moved toward the fill as far as it keeps 3:1 on the fill and the pattern (`greyed_mark`): at least
    3:1 on the lower of the two, in every colour and both themes (`Look::behind`). The theme's weak text is no option: it is see-through and
    reaches only about 1.8:1 on the darkest dark mix.
    (The old place of a dragged entry stays see-through at 40 %.) Both kinds come by start then id, so Tab goes down a
    column. A click opens any of them, but only the own ones can be moved and resized (`CalendarData::is_own`, by the
    link, as it is when the press becomes a drag). A new entry (a click on an empty quarter, a range, Cmd/Ctrl+N) is for
    the booking, its date locked.
  - It opens an hour before the booking's first entry, else at 9:00 (`booking_day.rs` of `oh3-calendar`; from the list
    of bookings, which is
    there before the entries are). A cancelled booking's entries show here all the same, and left of the zoom stands "Storniert:
    Die Einträge stehen nicht im Kalender."/"Cancelled: the entries are not in the calendar.".
  - It has a state of its own (`Calendars::booking`): its date comes from the booking in every frame and goes to no other
    calendar, nor does theirs come here. Its zoom lasts while the app runs and is not stored.
  - It watches the booking's day and the booking (`Watch.booking`), whose entries arrive apart (ADR 0008).
    `app/booking_entries.rs` puts both lists together, each entry once; a click, a drop and the new time shown at once find
    entries that are only in the booking's list.
  - On a rest day its columns are shaded like any rest day's and the line above the day says "Ruhetag", after the
    cancelled booking's line if there is one ("… · Ruhetag").
- **No studios:** the grid without entries and the hint "Lege zuerst ein Studio an"/"Add a studio first" centred in
  the body (the month too); New entry disabled; no chips.
- **Watch:** every frame the shown page reports the range of its days; the app watches it and 60 minutes (`BreakLength::MAX`) before
  and after it, as it does the entry sheet's day (`with_breaks`: the staffing rule needs an end or a start that close to the days
  shown, [staffing conflicts](staffing-conflicts.md)); only a change is sent (`OH3App::watch`). The grid and the month
  draw only their days. The entries of one watched booking arrive apart from these (`Watch.booking`, ADR 0008), so a cancelled
  booking's entries never show in the Overview or on a studio's page. Entries for a new range arrive a frame or more later; the grid is empty meanwhile.

## Creating, editing and deleting entries
The calendar reports what the user asked for (`CalendarAction`) and the app (`app/calendar_wiring.rs`) opens the entry
sheet (`oh3-sheets/src/entry_sheet.rs`, a modal like the studio sheet):
- **New entry** (toolbar button, Cmd/Ctrl+N): today at the next full hour for one hour, but at the latest 23:00–24:00
  (`next_full_hour`). The studio is the studio page's, else the first studio the Overview's filter shows, else (all
  hidden) the first studio.
- **A click on an empty quarter hour** of the grid (`NewAt`): that day and quarter (where the press began; the minute is
  clamped to the day before it is floored, so the 8 pt day edges give 00:00 and 23:45), one hour long, in the clicked
  column's studio (the page's studio on a studio page). A block is on top of the slot, so a click on a block edits it.
- **A click on a block or a month chip** (`OpenEntry`): the edit sheet of that entry.

The sheet has: the Title first, with an info icon by its label ("Optional. Without a title, the entry shows its booking's
title, else the customer's name.", see `docs/ui-conventions.md`; Tab goes icon, Title, Studio) and the focus on open; its
placeholder, while it is empty, is what the calendar shows for the entry without a title
(`oh3_calendar::block::main_text`),
from the draft as it is in that frame: in a booking, the booking's title, else its customer's name; standalone, the
customer's name, marked "(gelöscht)" if they were deleted; without a customer, none. A booking or customer just added from
the sheet counts, and a pick shows in the placeholder in the frame of the click. Then Studio and Type dropdowns (type
"none" allowed; studio with its colour dot) side by side, or under each other
in a sheet less than 360 pt wide, the date (a button showing the
day, named "Datum, Montag, 14. Dezember 2026" for screen readers, that opens the month picker, `widgets/month_picker.rs`, the same widget the toolbar's range label opens to go to a
date), Start and End dropdowns (every quarter hour; End up to 24:00; moving Start moves End along, keeping the
duration, capped at 24:00), the Booking, the Customer (only while the entry is in no booking) and a Note of four to eight rows. The customer is chosen with the customer
picker (`customers.md`), "Kein Kunde"/"No customer" allowed; another customer is a change like any other. A deleted customer
stays with the entry, marked "(gelöscht)"/"(deleted)", until another one is picked. But they get no upcoming entry that was not
upcoming for them before (ADR 0014): a past entry moved to today or later, one taken out of a cancelled booking, one put into an
upcoming booking of theirs. Then "Dieser Kunde ist gelöscht. Bitte einen anderen wählen."/"This customer is deleted. Please
choose another." stands under the customer at once and Save is disabled, until another customer, none, or another day or
booking is picked; in a booking, which has no customer field, "Der Kunde dieser Buchung ist gelöscht. Bitte eine andere
Buchung wählen."/"This booking's customer is deleted. Please choose another booking." stands under the booking. An entry dragged there stays in its place and nothing is sent; the banner says that the change could not be saved, and below it
"Anna Weber ist gelöscht. Neue oder künftige Kalendereinträge sind für diesen Kunden nicht möglich."/"Anna Weber has been deleted. New
or upcoming calendar entries are not possible for this customer.", as for any refusal of storage for a deleted customer. "New customer …" in the picker opens the customer sheet above the entry sheet, which keeps everything typed and takes no keys
meanwhile. Saved, the new customer is selected, by the name given until the list of customers has them; cancelled, the
selection stays as it was.
At 1200 × 800 the sheet of a new entry does not scroll (its fields are 7 pt apart instead of 10, `FIELD_GAP`).

**The booking** (`entry_sheet/booking.rs`; ADR 0014) is picked in a dropdown above the customer: "Ohne Buchung"/"No booking", "Neue
Buchung …"/"New booking …" in the accent colour, and the bookings of the draft's day that are not cancelled, in the order of
the app's list. The list always opens at its top, so a new booking is in view on a busy day too. A booking shows its
status icon, its title if it has one, its customer, and its people if known ("Familienshooting, Meier, 4 Personen"), cut
with "…" at the end in the field and in the list; a screen reader says the status first and the whole text. The booking the entry is in is listed also when it is cancelled.
- **In a booking** the sheet has no customer field: the booking's item above names the customer and the people ("–"
  while the app does not know the booking), and the error of a deleted customer stands under the booking. The date is
  locked: its button is disabled, with "Der Tag gehört zur Buchung. Er lässt sich dort
  ändern."/"The day belongs to the booking. Change it there." under it.
- **"Ohne Buchung"** frees the date and makes the booking's customer the entry's own. A deleted customer is kept only if the
  stored entry was for them already, itself or through its booking (storage refuses any other, ADR 0014); else nobody. Kept
  from a cancelled booking that is still to come, they are refused with the error above.
- **"Neue Buchung …"** opens the booking sheet above, on the draft's day, which is locked there, and for the draft's customer
  (not a deleted one). Saved, the new booking is selected, from what was saved until the app's list has it; cancelled, the
  selection stays. When the entry sheet is cancelled after that, the booking stays, without entries.
- **"Zur Buchung"/"Open booking"** stands beside the dropdown while the stored entry is in a booking. It closes the sheet and opens
  the booking's page (`Dialogs::take_booking_to_open`, `OH3App::open_booking`). With unsaved
  changes it is disabled and "Erst speichern oder abbrechen"/"Save or cancel first" stands over it, in the row of the
  field's label, so nothing moves while typing.

Errors (too long, no studio, end not after start) show under a field once it was
edited or a save was tried (a time that is wrong when the sheet opens shows its error at once); Save is disabled while a draft is invalid. Saving an edit without a change closes the sheet
and sends nothing. Any other Save sends one `SaveEntry` and keeps the sheet open and locked (fields, dropdowns, the date
button and all buttons disabled; Enter and Escape do nothing) until the worker's answer: success closes it, after half a
second a line "Saving …" shows above the buttons, and a failure unlocks it with everything typed and shows "The entry
could not be saved." with the technical text below it in destructive red (the page's banner stays out of it); the focus
goes back to what had it, scrolled fully into view above the failure text once; the next Save is a new attempt and
Cancel or Escape close the sheet as usual (ADR 0008). An entry the sheet cannot show exactly (off the 15-minute grid,
across midnight) keeps its stored time, and is checked for overlaps with it, while the date, the start and the end stay
as they opened; changing one of them sends the times of the sheet (ADR 0013). When the draft's time (the kept one, else
the sheet's) covers part of a rest day from today on ([ADR 0028](../adr/0028-rest-days.md)), a warning box
"Ruhetag"/"Rest day", the first of them, has a line per such weekday, in date order: "Montag ist als Ruhetag
eingestellt."/"Monday is set as a rest day.". It shows for new and existing entries of every type, not for an entry of a
cancelled booking, nor while the time is not valid or the rest days are not known yet; it only warns, Save still works.
When the draft overlaps another entry of the same studio (touching is no overlap; the edited entry never overlaps
itself), a warning box lists them ("10:00–12:00" and the main text, else "Entry"); it only warns, Save still works. The
box shows three lines of one row each (long titles are cut) and "+N weitere" for the rest (each box shows one line, the
count on the title row, while another box shows too); the footer's height is measured from the last frame, so the fields
scroll and the buttons stay in the window. Under it, while the draft's type binds a person or needs somebody free (also
an unknown type or no type; never a marker type) and too few people are free for it, another box ("Nicht genug Personen
im Dienst (N):") lists the entries it has staffing trouble with, in all studios; it too only warns ([staffing
conflicts](staffing-conflicts.md#entry-sheet)). For this the app watches the sheet's day as well (`Watch.sheet_day`, set
while the sheet is open and cleared on close; a change of only the sheet's day keeps the calendar's entries on screen
until the answer comes). Edit has Delete on the left, which opens the entry delete confirm (the main text, else the
time, and the day, all as the sheet opened; no count line, `docs/safety.md`); confirming sends `DeleteEntry` and closes
both.

Keys in the sheet: Enter saves when the focus was in a text field or nowhere at the start of the frame (`enter_saves`,
shared with the studio and entry type sheets; only a first press counts, not the repeat of a held key, so holding
Enter on "New entry" saves nothing; the frame the sheet opens in ignores Enter; not in the note, with a dropdown, the
date button, the customer picker or another button focused; not while a dropdown, the month picker, the customer list or
the title's info popup is open, nor while the delete confirm, the booking sheet or the customer sheet is above it, nor in the frames until the focus is back after that
closed, `ui-conventions.md`); Tab scrolls the fields so the focused control is in view (`style::keep_focus_in_view`; of a long note the part
its own area shows); Escape cancels (it closes an open dropdown, month picker, customer list or info popup first, and the confirm or the sheet above before
the sheet); a click on the backdrop does nothing.

## Dragging in the day and week grid
A press that moves more than egui's click distance (6 pt) is a drag; one that does not is a click, however long it lasts
(`style::apply` lifts egui's limit of 0.8 s, for the whole app). What lies under the point pressed counts, for a click
and a drag: the topmost block and its part, else the empty quarter. It is decided in the frame of the press and kept
(`drag::Pressed`), although egui gives the press to whatever is under the pointer at the end of that frame and the
content may scroll before the drag begins; an entry that has changed its time or is gone by then is not dragged. Only
the primary button drags. Every time snaps to 15 minutes and stays inside 00:00 to 24:00 of one day. There
is no drag in the Month, without studios, or from a press made while a dialog or a popup was open (the press that closes
the month picker never becomes one, however far it moves).

- **On empty space: select a range.** From the quarter pressed to the one under the pointer, up or down, both included,
  in the column pressed; moving sideways changes nothing. The release reports `NewRange` and the entry sheet opens
  with that start and end.
- **On a block: move it.** The duration and the point held stay. In the Week it goes to the day under the pointer (beside
  the columns, the nearest); in the combined Day only the time changes, never the studio. An entry that is part of a
  booking stays in its day column, the preview too: the booking's day is the day of all its entries (ADR 0014). Its link
  counts as it is when the press becomes a drag (`Pressed::drag`, `Drag::MoveInColumn`).
- **On a block's top or bottom edge: change its start or end**, at least 15 minutes long, in its own column. The handle
  is the outermost 8 pt (oh3-calendar's `style.rs` `RESIZE_HANDLE`), at most a quarter of the block's height.
- **Cannot be dragged:** an entry whose time the sheet cannot show exactly (off the 15-minute grid, across midnight;
  `drag::is_draggable`). It shows no resize cursor, does not move, and a click still opens it.
- **The drop saves at once** (`Reschedule`; shown optimistically, ADR 0008) and changes only the time. If it is refused, or
  there is no worker any more to save it, the entry goes back and the banner says so. A drop on the
  entry's own time, or on a start or end that does not exist that day (from 02:00 to before 03:00 on the spring-forward
  day: the entry would be shown somewhere else), sends nothing. The duration is kept in wall-clock time, so an entry
  moved across the hour of a clock change is an hour shorter or longer in real time.
- **Preview:** the range or entry where it would go, over the other blocks at the column's full width, with its time
  on a tag that stays in view; a selected range in the accent colour at 30 %, an entry in its look while the
  original stays in its lane at 40 %.
- **Ends without an action:** Escape, another mouse button, a second finger, the pointer or the window's focus lost, a
  dialog or popup opening, another range, mode or page, the entry or its studio gone from the list, no studio shown
  any more. The rest of that press does nothing: no new drag, no click on the release.
- **Meanwhile** the calendar's shortcuts, the zoom keys and a pinch do nothing. The mouse wheel scrolls, and the preview
  follows the content under the pointer. The grid does not scroll by itself at its edge (`ideas/calendar-extras.md`).
- **Cursor:** vertical resize over a handle and while resizing, the grabbing hand while moving.
- **Staffing marks** while dragging: the preview and the other blocks show the marks they would have after the drop, the
  old place none ([staffing conflicts](staffing-conflicts.md)).
- **Touch:** a finger that moves within 0.4 s (`drag::TOUCH_HOLD`) swipes: the grid scrolls both ways, also from a block,
  and nothing changes. A finger that rested longer drags as the mouse does, except on an entry that cannot be dragged,
  where it scrolls. A tap is a click, however long. A second finger ends the drag or the swipe, and two never start one.

## Persistence
`settings.ron` keys, once for the Overview (`overview_`) and once for the studio pages (`studio_`): `*_mode`
(`day|week|month`, `CalendarMode::key`), `*_hours` (the hours as a decimal number, "14", "11.2") and `*_weeks` (the
month view's weeks, 2 to 6, "6"); each missing or unknown value gives that page's default on its own: Day for the
Overview, Week for the studios, 14 and 6 (`configuration.md`). The old `calendar_*` keys are not read. The date and the studio
filter are not stored, nor is the zoom on the bookings' pages. Beside them, `overview_unpaid_open` keeps whether the
Overview's to-do panel is open ([to-do panel](todo-panel.md)). The toolbar's −/+ buttons act on the current mode's zoom (hours, or weeks in the Month).

## Key bindings
Active while a calendar page is shown, no sheet or dialog is open (`Dialogs::is_open`, which includes the entry sheet and its delete confirm; a new modal must add itself to it and to the
test in `oh3-sheets/src/tests.rs`), no popup is open (`egui::Popup::is_any_open`, the month picker) and no text field
has the focus; each key is consumed (`consume_key`) so egui does not act on it too. The plain keys (arrows, T, D, W, M)
do not fire with Shift or Alt held.

| Key | Action |
| --- | --- |
| ← / → | previous / next (day, week or month); not while a widget has the focus (the arrows move it) |
| T | today |
| D / W / M | Day / Week / Month |
| Cmd/Ctrl + `+` or `=` | zoom in (`+` on a German keyboard, `=` where `+` is Shift+`=`) |
| Cmd/Ctrl + `-` | zoom out |
| Cmd/Ctrl + N | new entry (opens the sheet; nothing without studios) |

On a booking's page only the zoom and Cmd/Ctrl + N act: its day and its mode are fixed.

`style::apply` (once at startup) sets `zoom_with_keyboard = false`, so Cmd +/−/0 never scale the whole UI. Besides
these, Tab moves through the toolbar, the chips, the blocks and cells, Space/Enter activates the focused one (egui's);
arrow keys move the focus instead while a widget has it (egui consumes them first). A block that gains the focus scrolls
into view (and the grid, where the page around it scrolls too) below the header row and right of the time axis (which cover the viewport's edges, so
`style::keep_focus_in_view` would leave it under them).

## Code
Entry sheet: `crates/oh3-sheets/src/entry_sheet.rs` (`EntrySheet`, its `Form`), `oh3-sheets/src/sheet_frame.rs`
(`SheetFrame`: the layout with the footer height measured from the last frame, the Enter and Escape guards and the
buttons, shared by every sheet whose fields scroll), `entry_sheet/logic.rs` (`Outcome`, `outcome`,
`end_after_moving_start`, overlaps, `staffing_lines`), `entry_sheet/ids.rs` (`Field`, `Ids`), `entry_sheet/booking.rs`
(the booking field and its rules), `entry_sheet/fields.rs` (the other dropdowns), `oh3-sheets/src/fields.rs` (text
fields, error line, warning box), `oh3-sheets/src/saving.rs` (`SaveState`: the wait for the worker's answer and its
status lines); tests in `entry_sheet/booking/tests.rs`,
`entry_sheet/{tests,flow_tests,booking_tests,open_booking_tests,customer_tests,deleted_customer_tests,enter_tests,error_tests,stored_time_tests,layout_tests,warning_tests,focus_tests,dropdown_tests,saving_tests}.rs`,
`oh3-sheets/src/{layer_tests,stacked_tests,stacked_booking_tests,three_sheets_tests}.rs` (the delete confirm and the
customer and booking sheets above it);
`oh3-sheets/src/confirm.rs` (`Target::Entry`), `oh3-sheets/src/enter.rs` (`enter_saves`, `enter_pressed`),
`crates/oh3-ui/src/widgets/{month_picker,customer_picker}.rs`; app tests in
`crates/oh3-app/src/calendar_tests/{entry_sheet,entry_booking}.rs` and `crates/oh3-calendar/src/tests/{go_to,slots}.rs`.
A click outside the open month picker only closes it: the
frame's grid and month clicks are dropped (`oh3_calendar::show` reads `Popup::is_any_open` before the toolbar).
`crates/oh3-calendar/src/` (crate `oh3-calendar`, ADR 0022): `state.rs` (`State`: mode, date, zoom, scroll target),
`booking_day.rs` (top hour and line of a booking's page), `lib.rs` (`show`, `Scope`, `CalendarData`, `CalendarOutput`,
`CalendarAction`, `until_next_minute`), `toolbar.rs`, `month.rs` (the month view), `zoom.rs` (pinch factor to weeks,
the hour under a point), `keys.rs` (shortcuts), `filter.rs` (the chips), `crates/oh3-ui/src/format.rs` (labels),
`grid.rs` (geometry as pure functions: `Geometry`, `columns`, `column_entries`, offsets; painting with the time axis,
`grid/header.rs` the sticky header row and its rest day label; header cells out of view keep their screen-reader name
and are not laid out; axis labels out of view are not painted), `block.rs` (text, name, look, status icon, painting),
`style.rs` (the calendar's sizes and opacities), `crates/oh3-ui/src/type_patterns.rs` (the patterns' geometry, colour
and names; also for the entry types' sheet and list); tests of the calendar alone in `src/tests.rs`, `src/tests/`
(grid, rest_days, blocks, patterns, booking_look, booking_day, month, zoom, keys, filter) and
`src/{grid,block,month}/tests.rs`, with the helpers other crates' tests use in `src/test_support.rs` (feature
`test-support`); whole-app tests (they start `OH3App`: booking_page, deleted_customer, app wiring, entry sheet, the
drag tests that open a sheet or send a command) in `crates/oh3-app/src/calendar_tests/`;
`crates/oh3-ui/src/format/tests.rs`; window test `crates/oh3-app/tests/window_calendar.rs`.
Staffing marks: `staffing_marks.rs` (where a block's bars go, painting them, hover text, the kept conflicts) and
`crates/oh3-ui/src/staffing_colors.rs` (their colours); tests in `staffing_marks/{tests,tape_tests}.rs` and
`tests/{staffing,staffing_text}.rs` ([staffing conflicts](staffing-conflicts.md)).
Dragging: `drag.rs` (pure: `Press`, `Pressed`, `Gesture`, `Drag`, `part_at`, `Drag::target`, `new_time`, `end`),
`day_blocks.rs` (the blocks, what a press becomes, swipe, preview, drop), `OH3App::reschedule` and `OH3App::show_update`
(a moved or edited entry shown at once); tests in `drag/tests.rs` and
`tests/{drag,drag_entry,drag_booking,drag_cancel,drag_press,drag_touch}.rs` (the halves that start the app:
`crates/oh3-app/src/calendar_tests/{drag,drag_entry,drag_booking,drag_cancel,drag_press}.rs`).
Wiring: `app.rs` (`clock`, `calendars`) and `app/calendar_wiring.rs` (`Calendars { overview, studio, booking }` from
settings and clock, the date copy and `hidden()` calls by `CalendarOutput::scope`, the watch, saving mode and zoom),
`pages/{overview,mod}.rs` (`PageContext::{calendars, now, calendar_output}`; the pages pass `!dialogs.is_open()` as the
shortcuts flag), sizes in `crates/oh3-ui/src/style.rs`, strings `calendar.*` in `locales/app.toml`. Core:
`oh3_core::{CalendarView, HourSpan, lanes, clip_to_day, local, iso_week}`.
