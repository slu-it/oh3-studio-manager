# Customers

The Customers page lists everyone who books: a search field over a sortable table, a sheet to add and edit a customer, and
deleting, which archives (ADR 0014). A sheet picks a customer with the customer picker. A customer has a page of their own (below). Customers are never erased: past bookings and entries keep the name, marked "(gelöscht)"/"(deleted)" wherever it shows, and
can still be edited; but a deleted customer gets nothing upcoming again (ADR 0014).

## Behaviour
- **Sidebar and page:** the row "Kunden"/"Customers" sits between Bookings and Studios, has no chevron and no
  submenu; opening it collapses any open one (`navigation.md`). The page starts with the header "Kunden"/"Customers" and
  its action "Neuer Kunde"/"New customer" (plus icon and text; the accessible name is the text). Below it the search
  field, below that the table.
- **Shared with Bookings:** the "new" button and the keys are in `pages/table_page.rs`; the search field's clear button
  and the "Keine Treffer" text are the strings `table.search_clear` and `table.no_match` (`bookings.md`).
- **Search field** (`widgets/search_field.rs`): full width, a magnifier at its left, the hint "Name, Telefon oder E-Mail
  suchen"/"Search name, phone or email" while empty, and, while it has text, an ✕ at its right end named "Suche
  leeren"/"Clear search" that clears it and keeps the focus in the field. Escape in the field clears the text and stays;
  in an empty field it leaves the field.
- **Search:** at every keystroke, `oh3_core::matches`: every word must be found, in the name or the email (contained,
  folded as `oh3_core::sort_key` folds for sorting: case, the accents of Europe's Latin alphabets and ß do not count, so
  "muller" finds "Müller", "strasse" "Straße" and "sahin" "Şahin", and a letter written with a combining mark is the
  same as the single character) or in the phone. There a word of nothing but digits and `+ - / ( )` compares by its
  digits, at least three, however either is grouped; such words next to each other may be one number ("+49 170 11"). So "Anna 0170" finds Anna by her name
  and her phone. Archived customers never appear.
- **Table** (`widgets/table.rs`, `ui-conventions.md`): columns Name (rank 0), E-Mail/Email (1), Telefon/Phone (2) and
  Buchungen/Bookings (3, so the first to go in a narrow window), all sortable, starting with Name ascending. Order of
  the text columns: `oh3_core::sort_key` of the column's text (folded as for the search), then the id (also when
  descending); customers with no value in the column come last in both directions. A pencil
  ("%{name} bearbeiten"/"Edit %{name}") and a trash ("%{name} löschen"/"Delete %{name}") per row; the pencil opens the edit
  sheet, a click on the row the customer's page. Empty: "Noch keine Kunden"/"No customers yet", with a search text "Keine Treffer"/"No
  matches". The row key is the `CustomerId`, so a press and the keyboard focus stay with their customer when rows move;
  the table's listing value is the search text, so a new search starts at the top.
- **Buchungen/Bookings column:** the number of the customer's bookings that are neither cancelled nor archived
  (`Directory::bookings()` holds no archived ones; the others count when their status `occupies()`); `0` for none. Fixed
  width, as wide as the title with its caret (more than three digits); the table widget has no right alignment, so the
  number stands under the start of the title. Sorted by the number, the fewest first (a second click: the most first),
  equal numbers by name (`sort_key`, ascending in both directions), then id. The picker uses the same cache and has no such
  column.
- **Rows are computed once per change:** `customer_rows.rs` has the pure function `visible_rows` (filter and order)
  and `RowCache`, which works the rows out again only when the customer list (`Directory::customers_generation`), the
  bookings list (`Directory::bookings_generation`, for the counts, worked out once per refresh as a map), the search text
  or the sort changed, not every frame.
- **State:** search text, sort and (by the table's id) scroll position survive switching pages, not a restart
  (`CustomersState` in `OH3App`).
- **Keys**, while no sheet, dialog or popup is open: Cmd/Ctrl+N opens the new-customer sheet, Cmd/Ctrl+F focuses the
  search field.
- **Customer sheet** (`oh3-sheets/src/customer_sheet.rs`): a modal like the entry sheet (`calendar.md`: width, scrolling
  fields in a short window, Enter, Escape, Tab, backdrop). Title "Neuer Kunde"/"New customer" or "Kunde
  bearbeiten"/"Edit customer"; fields Name (focused on open), E-Mail, Telefon, Notizen/Notes (four to eight rows);
  buttons Cancel and Save, when editing Delete at the left. Enter saves from the name, email and phone fields, not from
  the notes. The layout, the buttons and the Enter and Escape rules are the shared frame's
  (`oh3-sheets/src/sheet_frame.rs`), the fields those of `oh3-sheets/src/fields.rs` (`text_line`, `note_field`,
  `error_line`, `warning_box`).
  - Errors show under a field once it was edited or a save was tried; Save is disabled while anything is invalid. Name:
    empty ("Bitte einen Namen eingeben"), over 100 characters; email, phone, notes: the rules of `CustomerDetails::parse`.
  - **Email taken** (`oh3_core::email_owner`, ignoring case, archived customers and the one being edited left out): the
    error "Diese E-Mail-Adresse hat schon %{name}"/"%{name} already has this email address" under the field; Save is
    disabled.
  - **Similar customers** (`oh3_core::similar`: the same name ignoring case, or the same digits in the phone): a warning
    box in the look of the entry sheet's overlap box, "Ähnliche Kunden:"/"Similar customers:", a line each with the
    name, then the phone and the email, each with its icon (`contact::phone_first`: the phone may be what made the customer
    similar, so a long email cut at the box's edge never takes it; a screen reader hears "Anna Weber, Telefon …, E-Mail
    …"), at most three and "+N weitere"/"+N more"; Save works. The name and the phone count each when it is
    valid itself, so the box stays while another field is wrong. When editing, only if a valid name or phone differs
    from the stored one.
  - **Save:** an edit without a change (the cleaned data equal the stored) closes without a command. Any other Save sends
    `SaveCustomer`; the sheet stays open and locked until the worker's answer (`SaveState`, ADR 0008): success closes it, a
    failure shows "Der Kunde konnte nicht gespeichert werden."/"The customer could not be saved." with the technical text
    and keeps the typed text.
- **Delete** (the trash, or Delete in the sheet): the dialog of `confirm.rs` with the target `Customer`. Opening it sends
  `CheckCustomer(id, today)` (today: the Berlin date of `OH3App::clock`); the app forgets its last answer when it
  sends that, until then the dialog ignores it, and an answer for another customer is ignored. So an answer stored
  before the dialog opened never counts, and the Enter that opened it never closes it. Cancelled and opened again at once
  for the same customer, the first check's answer counts until the second one's arrives; nothing wrong is deleted, because
  the worker checks again when it archives.
  - Until the answer: "Kunde löschen?"/"Delete customer?", "„%{name}“ wird aus der Kundenliste entfernt. Bisherige
    Buchungen und Kalendereinträge behalten den Namen.", Delete disabled; the buttons stay in place when the customer turns out
    to be free.
  - Nothing upcoming: Delete sends `ArchiveCustomer(id, today, now)` and closes the dialog, and the sheet it was asked from.
  - Bookings (neither cancelled nor archived) or standalone entries from today on: "Kunde kann nicht gelöscht
    werden"/"Customer cannot be deleted", "„%{name}“ hat ab heute noch 1 Buchung und 2 Kalendereinträge."/"… still has 1 booking and
    2 calendar entries from today on." (a part with 0 is left out; German singular and plural right), and only "Schließen"/"Close",
    which Escape and Enter press too.
  - A failed check arrives only as `Failed(Load)` (the banner), naming no customer: a waiting dialog then shows "Es
    konnte nicht geprüft werden, ob der Kunde noch Buchungen oder Kalendereinträge hat."/"Could not check whether the customer still
    has bookings or calendar entries." in place of its text, Delete disabled, Cancel the way out. An answer that comes later decides. A worker that
    is gone (the command cannot be queued, or it ended before it answered) is a failed check too, without the banner.
  - A refusal by the worker all the same (a second instance changed the data) shows in the banner (`Failed(Save)`).

## The customer's page (`pages/customer_detail/`)
Opened by a click on a row of the table, by the customer on a booking's page and by the way back of a booking's page opened
from it ("‹ Anna Weber", also by itself when that booking is deleted) (`Page::Customer`, `navigation.md`); the sidebar
highlights "Kunden". Top to bottom:
- **The way back**, "‹ Kunden"/"‹ Customers", to the table. When the customer is deleted while the page is open, the table opens by
  itself (`Navigation::customers_changed`: the app's list keeps deleted customers, flagged `archived`).
- **Header:** the name; "Neue Buchung"/"New booking" (the booking sheet for this customer, on today; once saved, the booking's page opens with
  this customer as its way back), "Bearbeiten"/"Edit" (the
  customer sheet) and "Löschen"/"Delete" (the delete dialog above). Beside the name if it keeps 200 pt; else in the row of the way
  back; else, in the smallest window, in a row of their own under the name, from the left (Tab goes in the order seen).
- **Facts:** email and phone in one row that wraps, as the facts of a booking, each with its icon in the weak colour
  before it (a screen reader hears "E-Mail anna@…", "Telefon …", not the icon) and a copy button right after it ("E-Mail
  kopieren"/"Copy email", "Telefon kopieren"/"Copy phone"; the text goes to the system clipboard); the pair is one
  block, which goes to the next row as a whole, and a text longer than the row is cut; empty ones are left out. Then the
  notes, up to five lines high, then they scroll (`pages/note.rs`, shared with the booking's page). Each pair has an id
  of its own, made from the customer, so the keyboard focus stays on a copy button when the other fact comes or goes.
- **Segments** "Buchungen (3) | Kalendereinträge (2)"/"Bookings (3) | Calendar entries (2)" (`widgets/segmented.rs`) and one table filling the rest of
  the window, at least three whole rows high (the page scrolls where that does not fit; a control of the table that gets the
  focus brings the table into the page's view, by `Outcome::gained_focus`). Bookings is the first segment, also when empty.
  - **Bookings:** the Bookings page's table without the Customer column (the title then is never dropped, so it shows in
    the smallest window) but with its Paid column, and no payment filter, the same code (`pages::bookings::{columns,
    cell, labels}`, rows by `Listing` with the customer, all periods): newest day first, sortable; a click opens the
    booking's page, whose way back leads to this customer's page, the pencil and the trash work as there. The number is
    that of all the customer's bookings. Empty: "Noch keine Buchungen".
  - **Entries:** the customer's standalone entries and the entries of their bookings that are neither cancelled nor archived,
    past and upcoming alike (a cancelled or archived booking's are not listed, nor another customer's): status, date and
    time, studio, type, title (`customer_detail/entries.rs`; the table code is `tables.rs`); no pencil or trash. Date and time
    are one column "Datum & Uhrzeit"/"Date & time": the date as the bookings table writes it, one space, the time span
    ("Do., 17.12.2026 15:00–17:00"); never dropped in a narrow window, fixed at the bookings' date width plus their time
    width less one cell padding (both include their side paddings, so one is left between them). **Every column sorts** by a click on its title (caret on the sorted one, as on the bookings table): date
    and time by the entry's start (ascending: oldest first), status by `BookingStatus::ALL` (no booking, no status), studio
    by its name, type by its name, title by the shown title; texts by `sort_key` (folded as for the search), built once per sort, not
    in the comparator. An empty value (no status, type or title) comes last in both directions; ties by start, newest first,
    then by entry id. A visit starts newest first (date and time descending); the order is kept like the bookings' during the
    visit (`CustomerPageState.entries_sort`, reset by `enter`), and each segment keeps its own when one switches. It is worked
    out once per frame on the UI thread. The status column comes first, an icon alone as on
    the bookings table (glyph, the status name for screen readers and on hover, same title "Status") for an entry of a booking,
    empty for a standalone one. The title is the entry's, else its booking's (the calendar block's rule without the
    customer's name: the page is theirs). A click opens the Overview's day view on that date (Day mode), with the entry's studio
    shown again if the filter hides it, and the entry's sheet. They come from the worker's `CustomerEntries` (ADR 0008),
    not from the lists the calendars use; an entry of a booking cancelled since that list came is left out at once
    (`Directory::shows`, as in the calendars), before the worker's next list. While they are not known (the answer is
    still to come, or reading failed) the segment has no number ("Kalendereinträge") and the table says "Die Kalendereinträge sind noch nicht
    geladen"/"The calendar entries are not loaded yet", never "none"; known and empty: "Noch keine Kalendereinträge"/"No calendar entries yet".
  - **A visit:** the segment, the sort and the scroll position last until the page is left or another customer opens
    (`CustomerPageState`, kept by the app, `enter`/`leave`). The tables' `listing` value and the ids of the page's and the notes'
    scroll areas hold the customer and the visit number, so each visit starts at the top, with Bookings and the newest first.
- A booking cancelled, moved or deleted from here shows with the worker's next lists.

## Customer picker
`widgets/customer_picker.rs`, used by the entry sheet (`calendar.md`) and the booking sheet (`bookings.md`); it knows
nothing of entries and bookings.
- **Button:** as wide as the row, 44 pt, the arrow of egui's dropdowns at its right end (painted here, egui does not offer it). It shows the customer's name, "%{name}
  (gelöscht)"/"%{name} (deleted)" for a deleted one, without one "Kein Kunde"/"No customer" or, where a customer is required,
  "Kunde wählen"/"Choose customer", and "–" for an id the app cannot name. Accessible name "Kunde, …"/"Customer, …".
- **List:** a popup as wide as the button. The search field has the focus; below it "Kein Kunde"/"No customer" (only where
  allowed, whatever is searched for), then the customers found, searched and ordered as in the table by name (`customer_rows.rs`,
  deleted ones never): the name and below it, small and weak, the email, then the phone, each with its icon
  (`contact.rs`; the row says "Anna Weber, E-Mail …, Telefon …"), the one that exists if only one does. At most six rows
  of 44 pt, the rest scrolls; only the rows in view are drawn. Last, below the scrolling part, "Neuer Kunde …"/"New
  customer …", with a search text "„%{query}“ als neuen Kunden anlegen …"/"Add "%{query}" as a new customer …". No
  customer found: "Keine Treffer"/"No matches", without a search text "Noch keine Kunden"/"No customers yet". The list
  keeps the height it opened with while the user types, so nothing moves under the fingers.
- **Keys:** ↓ and ↑ move the highlight over all rows, the one that adds a customer last (they stop at the ends; from nowhere
  ↓ takes the first row), Enter takes the highlighted row and does nothing without one. Once something is typed the first
  customer found is highlighted, and without a match the row that adds one. The highlight stays with its customer when the
  list changes meanwhile, and is gone when that customer was deleted. Tab goes from
  the search field to its ✕, the list (one stop, framed; the arrows and Enter work there too), the last row, and then out,
  which closes the list. Escape closes the list, also with a search text. A click outside closes it.
- **Focus:** back on the button once the list closed, unless another control has it by then.
- **Use:** the sheet keeps a `CustomerPicker` and calls `show(ui, id, selected, required, directory)` each frame. It answers
  `Choice::Picked(Option<CustomerId>)` or `Choice::New(name)` and changes nothing itself. After the customer was added, the sheet
  calls `added(id, name)`: the button shows that name until the list of customers has them (the list comes after the answer,
  and not at all when reading it fails).

## Code
`crates/oh3-app/src/pages/customers/mod.rs` (page), `pages/customer_detail/{mod,facts,tables,state}.rs` (a customer's
page), `oh3-sheets/src/{customer_sheet,sheet_frame,confirm,fields}.rs`, `app/store_events.rs` (the failed check). In
`crates/oh3-ui/src/`: `customer_rows.rs` (filter, order and the bookings count, for the page and the picker),
`contact.rs` (email and phone with their icons and spoken names), `names.rs` (a customer's name as the app shows it,
with the mark), `widgets/search_field.rs`, `widgets/customer_picker.rs` (button, popup, keys) and
`customer_picker/list.rs` (rows, highlight, drawing); the store commands `SaveCustomer`, `ArchiveCustomer`,
`CheckCustomer` and their events are in `store.rs`. Strings `customer.*` in `locales/app.toml`. Model:
`crates/oh3-core/src/{customer,text,upcoming}.rs`.
