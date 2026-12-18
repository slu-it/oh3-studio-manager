# Staffing conflicts

Where the entries ask for more team members than are working, the calendar marks them. The rule is decided in
[ADR 0018](../adr/0018-staffing-conflicts.md); the flag per entry type and the number of people working are set in the
[configuration](configuration.md) and the [entry types](entry-types.md). Warn only: nothing is refused because of a mark.

## The rule in short
- An entry of a type that needs a person (`EntryType::needs_person`) keeps one person busy from its start until 15
  minutes (`BREAK`) after its end. Entries without a type or of an unknown type never count.
- All studios count together: one team. People working is one number, 1 to 9, stored in the database.
- **Overlap:** more such entries run at once than people work. Each entry is marked over the part of its time where that
  is so; its partners are the others running then.
- **Back-to-back:** an entry starts while others are still in their break and more are busy than people work. The one
  starting "starts too close"; those in their break "end too close". See the ADR for the exact rule and its examples.

## What counts
- The calendar works the rule out from every entry it has, before any filter: the studios the Overview's filter hides,
  the other studios on a studio's page, and the entries behind the booking's own on a booking's page all count
  (`calendar::show`, from `CalendarData::entries`).
- A cancelled booking's entries never count, on every page: also on that booking's own page, where they are drawn, they
  neither mark nor are marked (`Directory::shows` with no page). That covers the frames between a status change and the
  worker's next list too.
- While the worker has not said how many people work (`people_working` is `None` until its first
  `StoreEvent::PeopleWorking`), nothing is marked.
- **Today and later:** a block part on a day before today (the Berlin date of the app's clock) shows no marks, no hover
  text and no end of its name; all of today does, its hours that are past too. A block that crosses midnight from
  yesterday is marked on today's part only. Yesterday's entries still count: yesterday's 23:55 end counts against today's
  00:05 start. One helper decides it: `staffing_marks::shown_on(day, today)`.
- Only a part that holds a bar carries the hover text and the end of its name. A part without one (the middle of an
  entry across two midnights, or today's part of an entry whose only conflict lies on yesterday's) says nothing of the
  conflict, so what a part shows does not depend on which other days the view shows.

## Marks on day and week blocks
- Bars 4 pt thick, inside the block (it keeps its size), cut to its rounded corners (`style::BLOCK_CORNER`):
  - **amber** along the **top** edge of the part that holds the entry's start, when it starts too close;
  - **amber** along the **bottom** edge of the part that holds its end, when it ends too close; a part that holds neither
    (the middle of a split entry) has none;
  - **red** along the **left and the right** edge over each overlap span, cut to the part's day, from the span's start to its
    end.
  Both kinds can sit on one block; red is painted after amber, so it lies over it where a side bar meets the top or the
  bottom bar.
- Each bar has a 1-pt rim toward the block's fill, black or white, whichever contrasts more with the bar
  (`studio_colors::contrast_mark`), so it reads on every studio colour. The bar reaches at least 3:1 against its rim in
  both themes (test `every_mark_reaches_three_to_one_against_its_rim_in_both_themes`).
- Colours (`staffing_colors.rs`, a dark and a light value each, as ADR 0012 does for the studios):

  | mark | light | dark | rim |
  |---|---|---|---|
  | amber (back-to-back) | #C77700 | #FFB020 | black |
  | red (overlap) | #C62828 | #FF5A52 | white (light), black (dark) |
- Painted after the fill and the pattern and before the text and the status icon, so the text stays on top. In a short
  block the top bar runs under the top 3 pt of the first line (the text sits 2 pt below the block's top); the glyphs'
  room above their letters is mostly empty, so the text is left on top.
- On a booking's page the entries behind the booking's own have their bars and rims mixed with the panel to 25 %
  (`BEHIND_OPACITY`), as the rest of their look (`Look::behind`); the booking's own have full marks. The old place of a
  dragged entry keeps its marks, faded with it (40 %). Live marks while dragging, the month view's chips and the entry
  sheet come later.

## Hover text and name
- Hovering a block part with bars shows one line per partner: the overlaps first, then the entries it starts too close
  after, then those that start too close after it; each group by the partner's start.
  - „Überschneidung mit „Titel“ (Studio, 10:00–11:00)“ / `Overlaps "Title" (Studio, 10:00–11:00)`
  - „Keine 15 Minuten Pause nach „Titel“ (Studio, bis 10:00)“ / `No 15-minute break after "Title" (Studio, until 10:00)`
  - „Keine 15 Minuten Pause vor „Titel“ (Studio, ab 12:00)“ / `No 15-minute break before "Title" (Studio, from 12:00)`

  The title is the partner's main text (`block::main_text`), else "Termin" / "Entry". Times are Berlin wall clock; a time on
  another day than the block part's has that day before it ("So 13.12. 23:00" / "Sun 13 Dec 23:00"), the midnight that ends
  the part's day is "24:00". At most three lines, then "+N weitere" / "+N more". A partner the calendar's entries do not
  hold is left out. On touch the entry sheet explains (later).
- The accessible name of a block part with bars ends with ", Personalkonflikt" / ", staffing conflict", after the
  booking's status.

## Watch
- The calendar's watched range and the entry sheet's day are watched 15 minutes further on each side
  (`app/calendar_wiring.rs`, `with_breaks`): an end that close before the first day shown, or a start that close after the
  last, decides a back-to-back mark on the days shown. The grid and the month still draw only their days
  (`clip_to_range` in `grid::column_entries`);
  the entry sheet's overlap warning goes by the draft's own time, and a booking's page's entries and its "Link entry" list by
  the start's day, so none of them shows the extra entries.

## Cost
- One sweep, O(n log n) over the watched entries, on the UI thread. Measured (release build, aarch64 sandbox, 2 000 entries
  over six weeks in four studios, two of three types flagged, two people): 0.7 ms a frame; 1 000 entries 0.22 ms, 300
  entries 0.03 ms. So the result is kept from frame to frame in egui's memory (`staffing_marks::conflicts`) and worked out
  again only when the entries that keep someone busy (id and time, in order) or the number of people changed; building that
  list and comparing it costs 16 µs for 2 000 entries. The key is the list's content, not the slices' address: the app
  changes an entry's time in its list in place (`OH3App::show_entry`), and a booking's page builds its list anew each frame.

## Code
- `crates/oh3-app/src/calendar/staffing_marks.rs`: `Staffing` (the conflicts and today, handed to the grid), `conflicts`
  (the kept result), `of_part`, `shown_on`, `part_marks` and `bars` (pure geometry), `clipped` (a bar cut to the rounded
  block), `Marked::paint`, `hover_text`, `name_conflict`; tests in `calendar/staffing_marks/tests.rs`.
- `crates/oh3-app/src/staffing_colors.rs`: `ConflictKind`, `fill`, `rim`.
- Wiring: `CalendarData::people_working` (from `PageContext::calendar_data`), `calendar::show`, `grid::Grid::staffing`,
  `day_blocks::blocks`, `block::Block::staffing`; `app/calendar_wiring.rs` (`with_breaks`). Strings `calendar.staffing_*`
  in `locales/app.toml`.
- View tests in `calendar/tests/staffing.rs`, the app's wiring in `calendar/tests/{app,booking_page,entry_sheet}.rs`.
- Core: `oh3_core::{busy_entries, conflicts, Conflicts, EntryConflicts, PeopleWorking, BREAK}` (ADR 0018).
