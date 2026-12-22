# UI conventions

## Strings
- Every user-visible string comes from `locales/app.toml` via `t!("key")`, with German and English.
- Keys are dotted, grouped by view: `window.title`, `startup.db_error`.
- The language follows the Display setting (System = the OS locale: `en*` → English, otherwise German; ADR 0010).

## Theme
- The theme follows the Display setting (System = the OS theme; ADR 0010). Prefer `ui.visuals()` semantic colours.
  Every hard-coded colour has a dark and a light value. Studio colours come from `crates/oh3-ui/src/studio_colors.rs`
  (a light and a dark value each, ADR 0012), chosen by `visuals.dark_mode`. The staffing marks' amber and red come from
  `crates/oh3-ui/src/staffing_colors.rs` the same way. Colours are verified only in the real app, in both themes.

## Touch-ready
- The app is built for touch as well as mouse (ADR 0009): sizes come from `crates/oh3-ui/src/style.rs` (text sizes,
  `MIN_TOUCH` 44 pt, sidebar and row heights) and, for what only one crate uses, that crate's `style.rs`
  (`crates/oh3-calendar/src/style.rs`, `crates/oh3-app/src/style.rs`); never hard-code a size a constant there already
  names.
- Every tap target is at least 44 × 44 pt; egui widgets get that from `spacing.interact_size`, custom widgets check
  it themselves. The calendar is the exception (ADR 0009): month chips are 20 pt tall, the resize handles of a block
  are at most 8 pt, and a short block is as tall as its time. The target that is large enough lies behind them: the
  entry sheet a click opens, or the day's cell (44 pt or more) in the month view.
- A segmented control (`widgets/segmented.rs`) has equal segments where each fits its label; where equal ones would cut a
  label, each segment is as wide as its label plus padding, with less padding where only that fits, and the labels are scaled
  down only if even bare they do not fit the room.
- Icons come from egui-phosphor (Regular). Every icon-only button gets a translated accessible name; a custom widget
  reports role, label and selected state with `Response::widget_info`.
- An email or a phone number without a label of its own carries its icon in front (`contact.rs`, the one place for the
  icons); a screen reader hears the field's name instead ("E-Mail anna@…", "Telefon …"). Where the icon is painted, not
  a label, it has no node.
- Pages start with `pages::header` (title left, actions right; `pages::header_with` for something beside the title). A record's
  page has `pages::back_button` above it, its buttons are `pages::action` (icon and text), and a name that leads to another
  record is a `widgets/link.rs`. Where such a page scrolls, everything that takes the focus calls `style::keep_focus_in_view`.

- **The focus stays with a control by its id**, and egui counts up the ids of a `Ui`'s widgets and children: one widget more
  or less before a button hands its id, and the focus, to its neighbour. A control that comes after a part of varying length
  gets an id of its own: `pages::placed_action` in a row that wraps, `UiBuilder::scope_id` for a group, `ui.interact` with an id
  made from the record. (`id_salt` and `push_id` do not help: the count goes into those ids too.) A part that is there or not
  can count for one id either way: `ui.scope`, or `skip_ahead_auto_ids(1)` without it, as the banner above the page does
  and the app on pages without the Overview's side panel (`Panel::show` takes one id of the window's `Ui`). A click that
  takes the user to a page laid out in another width (a card of that panel) asks `request_discard`, so no frame shows
  the new page in the old width.

- **Lists that open from a button:** a dropdown (egui's `ComboBox`) closes at a pick. A list that ticks several
  (`widgets/tick_list.rs`, a `ComboBox` with `PopupCloseBehavior::CloseOnClickOutside` and a checkbox per item, ids from
  the item; used by the bookings' status filter and the Planning tab's rest days) stays open while ticking with the mouse,
  Space or Enter; a click beside it or Escape closes it, and so does the keyboard
  focus moving to a widget outside it (Tab after the last item), so that no list stays open over the field that has the
  keys. egui ends the focus at Escape and drops the focus of a checkbox that is gone: where the keyboard was on the button
  or in the list, the list gives the focus back to its button when it closes. Ids that a closing frame needs, as the
  checkboxes', come from the items, not from what was drawn.

- **Scroll positions** are kept by the id of the scroll area, which is made of the ids of the `Ui`s around it, not of the
  scroll areas around it: an area inside a page's area with a fixed salt has one position for all records. Give an area that shows
  a record an id made from the record (`pages/note.rs` takes it from its caller), and from the visit where each visit starts at
  the top. Exception: the day view on a booking's page keeps its sideways offset from one booking to the next, as the studio
  columns are the same.
- What fills the rest of a page that scrolls is measured from the top of the page's content, never by its place on the screen,
  which depends on how far the page is scrolled.

## Tables
- `widgets/table.rs` shows records with several fields that the user searches and sorts (customers, bookings), up to
  many thousand rows: only the rows in view and two above and below are drawn. `widgets/ordered_list.rs` is for a short
  list in an order the user sets by dragging, one name per row (studios, entry types).
- The caller sorts and filters. The table reports the order a title asks for (`Outcome::sort`) and the row to open, edit
  or delete (`Outcome::action`, by its index in this frame). `key`, `cell` and `labels` are called only for rows drawn,
  so keep them cheap.
- `key` gives a row's record, as its id does (`CustomerId`), never the index: when the list changes between press and
  release, the click still means the record pressed, and the keyboard focus stays with its record.
- Columns: `Width::Fixed` for texts of a known length (date, phone), `Width::Share` for names and the like. A width holds
  the cells' padding, 8 pt on each side. The table never scrolls sideways: in a narrow window the column with the highest
  `rank` is dropped first, the later one on a tie. Rank 0, what tells the rows apart, is never dropped.
- A cell may be an icon alone (`Cell` with an icon and no text): it stands in the middle of its cell, its `name` is its
  hover text, and a column marked `centered` puts its title (and caret) in the middle too. A column of such cells is
  `Fixed` to its title's width with the padding and the caret.
- Each table has its own `id`: its scroll position is kept by it while another page is shown. A new order or a new
  `listing` starts at the top. `listing` is `list_row::hashed` of everything that picks the records: search text, filters,
  period. When only the number of rows changes (a record was added or deleted), the position stays.
- Screen readers: a row is one button named by the cells shown, an icon by its `name`; a sorted title says its direction.
  Name the pencil and the trash with the record ("Edit Anna Weber"). Rows out of view are not in the accessibility tree,
  nor are dropped columns.
- The table scrolls the row that gets the keyboard focus into its own view, and no scroll area around it hears of that. A page
  that scrolls as a whole brings the table into its view when `Outcome::gained_focus` says so.
- A table page has the search field of `widgets/search_field.rs` above it (magnifier, hint, ✕ that clears, Escape clears
  and then leaves). The caller keeps the search text, the sort and a `RowCache`-like cache of the row order (recomputed
  only when the list, the text or the sort changed) in a state struct that outlives the page (`CustomersState`).
- The titles are in the colour of labels: the weak text colour is under 3:1 on the panel in both themes, too faint to find a
  column by.
- Known limits: a row that leaves the rows drawn (scrolled away with the wheel, or moved by a new order or filter) loses
  the keyboard focus. While the column the rows are sorted by is dropped, nothing shows the order.

## Long-running work
- Blocking I/O and heavy work never run in `ui()`. Run them on a worker thread and send results back via a
  channel, then `ctx.request_repaint()`.
- Database access goes through the store (`crates/oh3-ui/src/store.rs`, ADR 0008): views send commands and read the
  last confirmed list; only the storage worker thread touches SQLite. A new command names the lists it may change in
  `store/lists.rs`.
- A sheet that waits for its save uses `SaveState` and `WaitingSheet` (`crates/oh3-sheets/src/saving.rs`).

## Sheets
- A new sheet with text fields uses the shared frame (`crates/oh3-sheets/src/sheet_frame.rs`): it implements `Contents`
  (title, fields, warnings, which fields Enter saves from, whether it is valid) on the part that holds its draft, and
  acts on the `Answer` of `SheetFrame::show`. The frame owns the modal, the scrolling fields, the Delete, Cancel and Save
  buttons, the `SaveState`, and when Enter and Escape count. Fields come from `oh3-sheets/src/fields.rs`.
- **One sheet above another** (a new customer or booking from the entry sheet, a new customer from that booking's sheet: up
  to three): `Dialogs` opens it and remembers which sheet asked, which gets the saved record by the id in `Saved`: for a
  customer, which two sheets can ask for, by `customer_for` (an `Asking`); for a booking, which only the entry sheet asks
  for, by the flag `booking_for_entry`. A new pair needs: a `take_…` on the asking sheet that says what
  to open and calls `SheetFrame::opens_another` with the control that asked, such a note of who asked (cleared when a page
  opens the same sheet), and its place in
  `Dialogs::show`, where a sheet is drawn after the one that opens it and every layer that can be above a sheet counts in its
  `blocked`.
- **Focus after the layer above closed** (a stacked sheet or the delete dialog, however it closed): the frame gives it back to
  the control that opened it (`Above` in `sheet_frame.rs`), so the next Enter presses that and does not save the sheet. egui lets only
  the top modal of the last frame have the focus, so this happens in the second frame without the layer; up to that
  frame Enter and Escape, which were meant for the layer, do nothing.
- **Enter and Escape:** only a first press counts, not the repeats of a held key (`enter_pressed`, `escape_pressed`; a popup
  closes by egui's rule). A dropdown that gives the focus back to its button (`widgets/payment_filter.rs`,
  `widgets/tick_list.rs`) drops the repeats of a held Enter or Space while the button or an item has the focus
  (`widgets/keys.rs`, `drop_presses`); otherwise the Enter that picked an item reopens the list, and a held key would tick
  a checkbox again. A modal with another layer above it checks `blocked` before Escape: egui still calls it the top one
  in the frame after the layer opened. The shared frame also drops the repeats of the Enter that was down when the sheet opened or
  got its focus back, which would take the focus out of a text field or press a button; the studio and entry type sheets do not
  use the frame and lose the focus of their name field then. egui ends the focus at every Escape, repeats included: while the
  one that closed a layer or a list is held, the frame gives the focus back to what had it in the sheet, so the next Enter does
  not save.
- A single-line field as tall as a touch target sets `align(Align2::LEFT_CENTER)`: the theme puts its text at the top.
- **Info icon by a label** (`oh3-sheets/src/info_icon.rs`, `LineExtras::info` of `text_line_with`): its text shows on
  hover and as a popup under the icon on click, tap, or Space and Enter while it has the focus (touch, ADR 0009). The
  icon takes no room in the layout (the label's row keeps its height); its hit area is as tall as that row and at least
  44 wide. Escape closes the popup first, not the sheet (`escape_pressed`: no popup open). The text is also the icon's
  accessible description. Hovered or focused, the faint glyph gets a highlight behind it, and the focus also a ring in
  the selection stroke (the calendar's chips' focus ring).
- **A field whose empty value falls back to something** shows the fallback as its placeholder (`TextEdit::hint_text`, `LineExtras::hint`),
  and nothing when there is none.

## Storing state
- Domain data goes into the SQLite database (`oh3-storage`). Preferences (language, theme, the mode, hours and weeks of the
  Overview's calendar and of the studio pages, whether the Overview's to-do panel is open) and window
  geometry go through eframe persistence into `settings.ron` in the data folder (ADR 0010).
