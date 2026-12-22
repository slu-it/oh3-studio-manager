# Staffing conflicts

Where the entries ask for more team members than are working, the calendar marks them. The rule is decided in
[ADR 0018](../adr/0018-staffing-conflicts.md) and [ADR 0023](../adr/0023-planning-role-and-nobody-free.md); the planning role
per entry type, the number of people working and the break are set
in the [configuration](configuration.md) and the [entry types](entry-types.md). Warn only: nothing is refused because of a mark.

## The rule in short
- An entry of a type that binds a person (`EntryType::staffing` is `StaffingRole::Binds`, ADR 0023) keeps one person
  busy from its start until the break after its end. The break is the Planning setting (`BreakLength`): 5 to 60 minutes
  in steps of 5, 30 by default, stored in the database (`planning.break_minutes`, ADR 0018 amendment "configurable
  break"). Entries of a Marker type never bind a person; entries without a type or of an unknown type do not bind one either (they are watched, below).
- **Nobody free** (ADR 0023): every other entry, except those of a Marker type such as "Blockiert", needs somebody free
  while it runs; it is "watched", also when it has no type or a type that is not in the list. Where the bound entries
  keep at least as many people busy as work, it is warned, except where a bound entry of its own booking keeps someone
  busy (that person is with its customer). Marker entries are in neither list: never counted, never warned. A bound entry
  is never warned that nobody is free. The rule is in the core; the calendar draws it like an overlap and the entry sheet
  has a line for it (below).
- All studios count together: one team. People working is one number, 1 to 9, stored in the database beside the break;
  both travel together as `Planning`.
- **Overlap:** more such entries run at once than people work. Each entry is marked over the part of its time where that
  is so; its partners are the others running then.
- **Back-to-back:** an entry starts while others are still in their break and more are busy than people work. The one
  starting "starts too close"; those in their break "end too close". See the ADR for the exact rule and its examples.
- **Same booking:** an entry of a booking that starts in the break of another entry of the same booking ends that break
  there: the person goes straight on with the same customer, so the two never mark each other, also in two studios.
  Each start takes one break only, the one that ended last (the others rest their full break), so two entries of
  a booking ending together and one starting after them still leave one person on a break. The break after the last
  of them is the full break, two of them running at once still overlap, and entries of different bookings or
  standalone ones never chain, even for one customer (ADR 0018, amendment "same booking").

## What counts
- The calendar works the rule out from every entry it has, before any filter: the studios the Overview's filter hides,
  the other studios on a studio's page, and the entries behind the booking's own on a booking's page all count
  (`grid::show` through `day_blocks::conflicts`, and `show_month` in `crates/oh3-calendar/src/lib.rs`, from
  `CalendarData::entries`).
- A cancelled booking's entries never count, on every page: also on that booking's own page, where they are drawn, they
  neither mark nor are marked (`Directory::shows` with no page). That covers the frames between a status change and the
  worker's next list too.
- While the worker has not said how many people work and how long the break is (`planning` is `None` until its first
  `StoreEvent::Planning`), nothing is marked.
- **Today and later:** a block part on a day before today (the Berlin date of the app's clock) shows no marks, no hover
  text and no end of its name; all of today does, its hours that are past too. A block that crosses midnight from
  yesterday is marked on today's part only. Yesterday's entries still count: yesterday's 23:55 end counts against today's
  00:05 start. One helper decides it: `staffing_marks::shown_on(day, today)`.
- Only a part that holds a bar carries the hover text and the end of its name. A part without one (the middle of an
  entry across two midnights, or today's part of an entry whose only conflict lies on yesterday's) says nothing of the
  conflict, so what a part shows does not depend on which other days the view shows.

## Marks on day and week blocks
- Bars 6 pt thick, inside the block (it keeps its size), cut to its rounded corners (`style::BLOCK_CORNER`):
  - **amber** along the **top** edge of the part that holds the entry's start, when it starts too close;
  - **amber** along the **bottom** edge of the part that holds its end, when it ends too close; a part that holds neither
    (the middle of a split entry) has none;
  - **red** along the **left and the right** edge over each overlap span, cut to the part's day, from the span's start to its
    end; a watched entry has the same red bars over each of its **nobody free** spans (`EntryConflicts::no_one_free`),
    pixel for pixel as an overlap's: `part_marks` clips both lists into `PartMarks::overlaps` (an entry is never bound and
    watched, so they do not mix), and the text inset is the same.
  Both kinds can sit on one block; red is painted after amber, so it lies over it where a side bar meets the top or the
  bottom bar.
- Each bar is a warning tape: the bar's colour with diagonal stripes in black or white by APCA contrast with
  the bar's colour (`studio_colors::contrast_mark`, ADR 0021), so it reads on every studio colour, also where a studio's colour is
  close to the bar's. The stripes are 4 pt wide and 8 pt apart, measured along the bar's length (horizontally on the top
  and the bottom bar, vertically on a side bar), at 45°, rising to the right on every bar. They are anchored to the
  block's top left corner, so they keep their place on the block while the grid scrolls or the block is dragged, and each
  is cut to the bar and the block's rounded shape (`staffing_marks::tape_stripes`). The bar's colour reaches at least 3:1
  against its stripes in both themes (test `every_mark_reaches_three_to_one_against_its_stripes_in_both_themes`). There is
  no rim.
- Colours (`staffing_colors.rs`, a dark and a light value each, as ADR 0012 does for the studios):

  | mark | light | dark | stripes |
  |---|---|---|---|
  | amber (back-to-back) | #C77700 | #FFB020 | white (light), black (dark) |
  | red (overlap) | #C62828 | #FF5A52 | white |
- Painted after the fill and the pattern and before the text and the status icon. The text never lies on a bar: a part's
  text area (and with it the status icon) keeps 6 pt more from each edge that carries a bar in that part. A top bar
  moves the text 6 pt down, any side bar narrows it by 6 pt on both sides for the whole part (not per span), a bottom bar
  ends it 6 pt higher, so the time line drops out sooner where it no longer fits (`staffing_marks::Inset`,
  `Marked::inset`, used by `block::paint_lines`).
- On a booking's page the entries behind the booking's own have their bars and stripes mixed with the panel to 25 %
  (`BEHIND_OPACITY`), as the rest of their look (`Look::behind`); the booking's own have full marks. While an entry is dragged,
  its old place shows no marks (see Dragging); the month view's chips have a stripe instead (see Month). The entry
  sheet has its own box (see Entry sheet).

## Dragging
- While an entry is moved or resized in the Day or Week grid, the conflicts are those the entries would have after the
  drop: the dragged entry runs at the drag's target (the quarter hours the preview shows, on the target column's day), its
  stored time does not count. The studio does not matter to the rule.
  - A watched entry dragged into a time where everybody is bound shows the bars on its preview; a bound entry dragged
    there marks the watched entries it now blocks; dragged out, the bars go.
  - The preview (the target rectangle) carries the marks of its entry at the target, as a block does; its time tag sits
    below the top bar if it has one (6 pt lower), so it does not hide it. Every other block
    shows the marks it would then have: one that would conflict gains them, one that would be freed loses them. Their hover
    text and name follow.
  - The old place (the faded block) shows no marks while the drag is in progress.
  - A target on a day before today shows no marks on the preview (`shown_on`); other blocks on today or later keep theirs.
  - A range selected for a new entry changes nothing: it has no type yet. Neither does a press that has not become a drag,
    nor a drag that is cancelled (Escape, a second finger): in the frame it ends the marks are those of the stored times.
- The target is worked out first in each frame, from that frame's pointer, inside the grid's scroll area where the content's
  origin is known (`day_blocks::aim`), and the conflicts, the blocks and the preview all go by it: the marks never lag a
  frame behind the preview. In the frame of the drop the marks show the target, in the next the stored time.
- The sweep runs once a frame, on the list with the dragged entry's time swapped
  (`staffing_marks::conflicts_moved`: the entry runs at its target in the list that holds it, bound or watched; a marker
  type, or a cancelled booking, changes nothing). The kept result's
  key is the list's content, so it is a miss only while the target changes. The grid works the conflicts out itself
  (`Grid::planning`), so during a drag the stored list is not swept as well.

## Month
- A chip of an entry with a conflict on that day has a 4-pt stripe on its left edge, inside the chip and cut to its rounded
  corner, as a tape like a block's bars (the stripes are 4 pt wide and 8 pt apart along the chip's height, anchored to
  its top left corner), and its text starts 4 pt further right, right of the stripe: red if the entry has an overlap or a nobody free span on that day, else amber (a
  back-to-back mark). Only on days from today on (`shown_on`), and only where that day's part would carry a bar on the Week
  grid (an entry across midnight that conflicts on the first day only has the stripe on that day's chip).
- The chip's accessible name ends with ", Personalkonflikt" / ", staffing conflict" like a block's
  (`staffing_marks::name_conflict`). There is no hover text on a chip: a click opens the sheet, which explains ([entry sheet](#entry-sheet)).
- The month gets the conflicts as the grid does, from every entry, whichever studio the filter hides
  (`MonthGrid::staffing`, worked out in `show_month` in `crates/oh3-calendar/src/lib.rs`).

## Hover text and name
- Hovering a block part with bars shows one line per partner: the overlaps first, then the entries it starts too close
  after, then those that start too close after it; each group by the partner's start. Between the overlaps and the breaks
  come the entries that keep everybody busy while a watched entry runs ("nobody free", `no_one_free_partners`).
  - „Überschneidung mit „Titel“ (Studio, 10:00–11:00)“ / `Overlaps "Title" (Studio, 10:00–11:00)`
  - „Niemand frei: „Titel“ (Studio, 10:00–11:00)“ / `Nobody free: "Title" (Studio, 10:00–11:00)` (key
    `calendar.staffing_no_one_free`; times as the overlap line gives them)
  - „Keine 30 Minuten Pause nach „Titel“ (Studio, bis 10:00)“ / `No 30-minute break after "Title" (Studio, until 10:00)`
  - „Keine 30 Minuten Pause vor „Titel“ (Studio, ab 12:00)“ / `No 30-minute break before "Title" (Studio, from 12:00)`

  The minutes are the planning's break (`%{minutes}`, 30 shown here); the Planning tab sets it.
  The title is the partner's main text (`block::main_text`), else "Eintrag" / "Entry". Times are Berlin wall clock; a time on
  another day than the block part's has that day before it ("So 13.12. 23:00" / "Sun 13 Dec 23:00"), the midnight that ends
  the part's day is "24:00". At most three lines, then "+N weitere" / "+N more". A partner the calendar's entries do not
  hold is left out. The entry sheet explains it too ([below](#entry-sheet)).
- The accessible name of a block part with bars ends with ", Personalkonflikt" / ", staffing conflict", after the
  booking's status.

## Entry sheet
- The last warning box, below the rest day box and the studio overlap box (`entry.staffing_title`, "Nicht genug
  Personen im Dienst (N):" / "Not enough people working (N):", N the number of people working). It only warns: Save still
  works.
- It shows when the draft's type binds a person or needs somebody free (also a draft without a type or with one not in
  the list: `Counted::Bound` for a type that binds, else `Counted::Watched`), never for a Marker type, the planning (people working, break) is known, its time (the kept one, else the
  draft's) is valid, its time ends after the start of today (some part of it lies on today or later), the draft is not an
  entry of a cancelled booking, and it has a partner. A time that ends exactly at today's midnight does not reach today.
  The sheet is about the entry as a whole: once any part of its time is today or later it warns for every partner, also
  when the conflict lies only on yesterday's part, where the calendar marks nothing (it marks today's part of a
  yesterday-to-today entry, so the sheet agrees with it there).
  The draft stands in for the edited entry (a new one is a fresh id), at the stored time where the sheet keeps it, else
  at its own, with the booking of its link: right after an entry of its own booking it needs no break. The other
  entries are those that keep someone busy or need somebody free, in all studios, without a cancelled booking's:
  `staffed_of`, the function the calendar counts with too (`staffing_marks::staffed_of`, both lists).
- One line per partner, each once (the core never has a partner in two of an entry's groups, so the sheet does not
  deduplicate): the overlaps first, then those that keep everybody busy (a watched draft), then the short breaks (starts or ends too
  close, one list), each by start, then id (`logic::Shares`: `Overlap`, `NoOneFree`, `TooClose`). A draft is either bound or
  watched, so a box has overlaps or nobody-free lines, not both. The kind comes first, so a cut line keeps it: "Überschneidung: 12:00–14:00 Hochzeit Müller, Studio B" /
  "Keine 30 Min. Pause: …" "Niemand frei: …" (EN "Overlap: …", "Nobody free: …", "No 30-min break: …"; key `entry.staffing_no_one_free`; the minutes are the planning's break). The time is
  the partner's part of the draft's day; a partner that has none there shows its start's day with the short date in front ("Di 15.12. 00:00–01:00 …"). The text is
  the main text, else "Eintrag" / "Entry". The spoken text is the shown text.
- Lines per box: three and "+N weitere" / "+N more" on a row of its own for one box, like the overlap box. While more
  than one shows, each shows one line and its count right-aligned on the title row (`WARNINGS_TOGETHER_LINES` in the sheet
  frame, `warning_box` in `oh3-sheets/src/fields.rs`), so that the fields (102 points at least, room for the focused
  note), the boxes and the buttons fit 800 × 500 with the sheet's padding intact. After a failed save with all three
  boxes, the heading and the buttons are still in that window, but the sheet's padding is partly outside it. The title
  row is as high as its label (not a touch target) in every box.
- `Contents::warnings` of the sheet frame gives the boxes in the order they are drawn; the footer height is measured from
  the last frame.
- `Known.planning` is the app's `planning`.

## Watch
- The calendar's watched range and the entry sheet's day are watched 60 minutes further on each side, the longest break
  (`BreakLength::MAX`), whatever the break set (`app/calendar_wiring.rs`, `with_breaks`): an end that close before the
  first day shown, or a start that close after the last, decides a back-to-back mark on the days shown, and a change of
  the break needs no new watch. The grid and the month still draw only their days
  (`clip_to_range` in `grid::column_entries`);
  the entry sheet's day is the draft's day joined with the kept time, if there is one (it may run over midnight, `EntrySheet::watched_range`),
  so the staffing warning has the entries a break around that time too; the entry sheet's overlap warning goes by the kept time if there is one, else the draft's own, and a booking's page's entries and its "Link entry" list by
  the start's day, so none of them shows the extra entries.

## Cost
- O(n log n) on the UI thread: the sweeps over the bound entries' starts, ends and break ends, plus the merge of each
  booking's busy spans for the watched entries. Measured before ADR 0023, with bound entries only (release build,
  aarch64 sandbox, 2 000 entries over six weeks in four studios, two of three types flagged, two people): 0.7 ms a frame;
  1 000 entries 0.22 ms, 300 entries 0.03 ms; not measured again with watched entries. So the result is kept from frame to frame in egui's memory (`staffing_marks::conflicts`) and worked out
  again only when the entries that keep someone busy or are watched (id, time and booking, in order, both lists: the key is
  the whole `Staffed`, so a change in either recomputes) or the planning (the number of
  people or the break) changed; building that list and comparing it costs 16 µs for 2 000 entries (measured with the bound list only, before ADR 0023 added the watched one). The key is the list's content, not the slices' address: the app
  changes an entry's time in its list in place (`OH3App::show_entry`), and a booking's page builds its list anew each frame.

## Code
- `crates/oh3-calendar/src/staffing_marks.rs`: `Staffing` (the conflicts and today, handed to the grid and the month),
  `conflicts`
  and `conflicts_moved` (the kept result), `staffed_of`, `of_part`, `marked`, `stripe`, `shown_on`, `part_marks` and `bars` (pure geometry), `clipped` (a bar cut to the rounded
  block), `tape_stripes`, `Inset`, `Marked::paint`, `name_conflict`; `hover_text` in `staffing_marks/hover.rs`; tests in
  `crates/oh3-calendar/src/staffing_marks/{tests,tape_tests}.rs`.
- Entry sheet: `oh3-sheets/src/entry_sheet/logic.rs` (`staffing_lines`, `partners`, `staffing_line`),
  `oh3_calendar::staffed_of`, `Form::warnings` in
  `oh3-sheets/src/entry_sheet.rs`, `Known.planning` (`oh3-sheets/src/lib.rs`); strings `entry.staffing_*`; tests
  in `entry_sheet/{staffing_tests,nobody_free_tests,warning_tests,layout_tests}.rs`.
- `crates/oh3-ui/src/staffing_colors.rs`: `ConflictKind`, `fill`, `stripe`.
- Wiring: `CalendarData::planning` (from `PageContext::calendar_data`), `oh3_calendar::show`,
  `grid::Grid::planning`,
  `day_blocks::{aim, conflicts, blocks, follow}`, `block::Block::staffing`, `month::MonthGrid::staffing`; `app/calendar_wiring.rs` (`with_breaks`). Strings `calendar.staffing_*`
  in `locales/app.toml`.
- View tests in `crates/oh3-calendar/src/tests/{staffing,nobody_free,staffing_text,drag_staffing,month_staffing}.rs`, the app's
  wiring in `crates/oh3-app/src/calendar_tests/{app,booking_page,entry_sheet}.rs`.
- Core: `oh3_core::{staffed_entries, conflicts, draft_conflicts, Staffed, Counted, Busy, Conflicts, EntryConflicts,
  PeopleWorking, BreakLength, Planning}` (ADR 0018, 0023; `PeopleWorking`, `BreakLength`, `Planning` in
  `staffing/planning.rs`); the rule's tests of the break in `crates/oh3-core/src/staffing/tests/break_tests.rs`.
- Nobody free (ADR 0023): `crates/oh3-core/src/staffing/no_one_free.rs` warns the watched entries
  (`EntryConflicts::no_one_free`, `no_one_free_partners`); tests in `staffing/tests/no_one_free.rs`. The calendar
  (`staffing_marks::conflicts_of`) and the entry sheet (`entry_sheet/logic.rs::staffing_lines`) pass both lists.
