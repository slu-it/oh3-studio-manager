# Customers

The Customers page lists everyone who books: a search field over a sortable table, a sheet to add and edit a customer, and
deleting, which archives (ADR 0014). The customer's own page follows later (a click on a row opens the edit sheet until
then). Customers are never erased: past bookings and entries keep the name.

## Behaviour
- **Sidebar and page:** the row "Kunden"/"Customers" sits between the Overview and Studios, has no chevron and no
  submenu; opening it collapses any open one (`navigation.md`). The page starts with the header "Kunden"/"Customers" and
  its action "Neuer Kunde"/"New customer" (plus icon and text; the accessible name is the text). Below it the search
  field, below that the table.
- **Search field** (`widgets/search_field.rs`): full width, a magnifier at its left, the hint "Name, Telefon oder E-Mail
  suchen"/"Search name, phone or email" while empty, and, while it has text, an ✕ at its right end named "Suche
  leeren"/"Clear search" that clears it and keeps the focus in the field. Escape in the field clears the text and stays;
  in an empty field it leaves the field.
- **Search:** at every keystroke, `oh3_core::matches` over name and email as text (every word must be contained, ignoring
  case) and the phone as a phone (a query of at least three digits and nothing but digits, spaces and `+ - / ( )`
  matches by the digits, however either is grouped). Archived customers never appear.
- **Table** (`widgets/table.rs`, `ui-conventions.md`): columns Name (rank 0), E-Mail/Email (1), Telefon/Phone (2), all
  sortable, starting with Name ascending. Order: `oh3_core::sort_key` of the column's text (case and umlauts ignored),
  then the id (also when descending); customers with no value in the column come last in both directions. A pencil
  ("%{name} bearbeiten"/"Edit %{name}") and a trash ("%{name} löschen"/"Delete %{name}") per row; the pencil and a click on
  the row open the edit sheet. Empty: "Noch keine Kunden"/"No customers yet", with a search text "Keine Treffer"/"No
  matches". The row key is the `CustomerId`, so a press and the keyboard focus stay with their customer when rows move;
  the table's listing value is the search text, so a new search starts at the top.
- **Rows are computed once per change:** `pages/customers/rows.rs` has the pure function `visible_rows` (filter and order)
  and `RowCache`, which works the rows out again only when the customer list (`Directory::customers_generation`), the
  search text or the sort changed, not every frame.
- **State:** search text, sort and (by the table's id) scroll position survive switching pages, not a restart
  (`CustomersState` in `OH3App`).
- **Keys**, while no sheet, dialog or popup is open: Cmd/Ctrl+N opens the new-customer sheet, Cmd/Ctrl+F focuses the
  search field.
- **Customer sheet** (`dialogs/customer_sheet.rs`): a modal like the entry sheet (`calendar.md`: width, scrolling fields in
  a short window, Enter, Escape, Tab, backdrop). Title "Neuer Kunde"/"New customer" or "Kunde bearbeiten"/"Edit customer";
  fields Name (focused on open), E-Mail, Telefon, Notizen/Notes (four to eight rows); buttons Cancel and Save, when
  editing Delete at the left. Enter saves from the name, email and phone fields, not from the notes. The layout, the
  buttons and the Enter and Escape rules are the shared frame's (`dialogs/sheet_frame.rs`), the fields those of
  `dialogs/fields.rs` (`text_line`, `note_field`, `error_line`, `warning_box`).
  - Errors show under a field once it was edited or a save was tried; Save is disabled while anything is invalid. Name:
    empty ("Bitte einen Namen eingeben"), over 100 characters; email, phone, notes: the rules of `CustomerDetails::parse`.
  - **Email taken** (`oh3_core::email_owner`, ignoring case, archived customers and the one being edited left out): the
    error "Diese E-Mail-Adresse hat schon %{name}"/"%{name} already has this email address" under the field; Save is
    disabled.
  - **Similar customers** (`oh3_core::similar`: the same name ignoring case, or the same digits in the phone): a warning
    box in the look of the entry sheet's overlap box, "Ähnliche Kunden:"/"Similar customers:", a line each with name and
    phone, at most three and "+N weitere"/"+N more"; Save works. The name and the phone count each when it is valid
    itself, so the box stays while another field is wrong. When editing, only if a valid name or phone differs from the
    stored one.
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
    Buchungen und Termine behalten den Namen.", Delete disabled; the buttons stay in place when the customer turns out
    to be free.
  - Nothing upcoming: Delete sends `ArchiveCustomer(id, today, now)` and closes the dialog, and the sheet it was asked from.
  - Bookings (neither cancelled nor archived) or standalone entries from today on: "Kunde kann nicht gelöscht
    werden"/"Customer cannot be deleted", "„%{name}“ hat ab heute noch 1 Buchung und 2 Termine."/"… still has 1 booking and
    2 entries from today on." (a part with 0 is left out; German singular and plural right), and only "Schließen"/"Close",
    which Escape and Enter press too.
  - A failed check arrives only as `Failed(Load)` (the banner), naming no customer: a waiting dialog then shows "Es
    konnte nicht geprüft werden, ob der Kunde noch Buchungen hat."/"Could not check whether the customer still has
    bookings." in place of its text, Delete disabled, Cancel the way out. An answer that comes later decides. A worker that
    is gone (the command cannot be queued, or it ended before it answered) is a failed check too, without the banner.
  - A refusal by the worker all the same (a second instance changed the data) shows in the banner (`Failed(Save)`).

## Code
`crates/oh3-app/src/pages/customers/{mod,rows}.rs` (page, filter and order), `widgets/search_field.rs`,
`dialogs/{customer_sheet,sheet_frame,confirm,fields}.rs`, `app/store_events.rs` (the failed check); the store commands
`SaveCustomer`, `ArchiveCustomer`, `CheckCustomer` and their events are in `store.rs`. Strings `customer.*` in
`crates/oh3-app/locales/app.toml`. Model: `crates/oh3-core/src/{customer,text}.rs`.
