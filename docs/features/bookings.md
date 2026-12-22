# Bookings

The Bookings page lists what customers booked: a period switch, a status filter, a payment filter and a search field over a sortable table,
a page for each booking, and a sheet to add and edit one. Deleting archives (ADR 0014). A booking belongs to one customer and one day and
has a status, whether it is paid, an optional number of people, a title and a note, and any number of calendar entries,
which are put into it
in the entry sheet or on the booking's page (a booking without entries shows "Noch keine Kalendereinträge"/"No calendar entries yet"). Past bookings keep the customer's name, also after the
customer was deleted.

## Behaviour
- **Sidebar and page:** the row "Buchungen"/"Bookings" sits between Overview and Customers, has no chevron and no submenu
  (`navigation.md`, `Page::Bookings`). The header has "Buchungen"/"Bookings" and "Neue Buchung"/"New booking". Below it
  come the controls (period segmented control "Anstehend/Vergangen/Alle", the status filter and the payment filter; in a
  narrow window the filters wrap below the control and each other), the search field and the table.
- **Period:** "Anstehend"/Upcoming is the start: bookings of today and later (`oh3_core::is_upcoming`); "Vergangen"/Past:
  before today; "Alle"/All. Today is the Berlin date of the app's clock; the page asks for a frame every minute so the
  lists move on at midnight.
- **Status filter** (`widgets/status_filter.rs` on `widgets/tick_list.rs`, a set of statuses
  `booking_status::StatusSet`): a button as wide as the
  status dropdown, with its arrow, opens a list with a checkbox for each status in the order Requested, Confirmed,
  Editing, Done, Cancelled, each with its icon (`booking_status.rs`: Angefragt question mark, Bestätigt calendar with
  check, Nachbearbeitung magic wand, Abgeschlossen check, Storniert prohibition sign) and name. A tick or an untick
  changes the table at once and leaves the list open; a click beside the list or Escape closes it. The page starts with
  every status but Storniert/Cancelled ticked; the choice survives switching pages, not a restart. The button shows
  "Alle Status"/"All statuses" with all five, the icon and name of a single one, the icons alone of two to four (at the
  start four), and "Kein Status"/"No status" with none (`booking.no_status`). Its accessible name is "Status: " and the
  ticked names (`booking.status_filter_name`), or "Alle Status"/"Kein Status" alone; its hover text and value are the
  names. Keys: the button is one Tab stop, Space or Enter opens the list, Tab and Shift+Tab move through the checkboxes,
  Space or Enter ticks the focused one, Escape closes. A held Enter or Space acts once: it neither
  ticks again nor reopens or closes the list. Tab after the last checkbox goes on to the search field and closes the
  list behind it (when the keyboard focus moves to a widget outside the button and the list while it is open), so the
  next Escape is the search field's; a focus that was elsewhere when the list opened (a screen reader) leaves it open.
  Each checkbox's id comes from its status. When the list closes while the keyboard focus was on the button or in the
  list (also by a click on the button), the focus goes back to the button (egui ends it at Escape; a dropdown loses it);
  a mouse user's click beside the list focuses nothing. A click beside the open list closes it and is none on the table
  under it (`Popup::is_any_open`, read before the list closes, as in `oh3_calendar::show`). The bookings table on a
  customer's page lists every status, cancelled ones too (`CustomerPageState::listing`; `Listing::default()` is every
  status, the Bookings page sets its start itself).
- **Payment filter** (`widgets/payment_filter.rs`, `booking_status::Payment`): a dropdown right after the status filter,
  in the same wrapping row, as wide as the status dropdown (`status_dropdown::WIDTH`). Items: "Alle Zahlungen"/"Any
  payment" (`booking.payment.all`, the start), "Bezahlt"/"Paid" with the euro icon before it in the list and on the
  button (`booking.paid`), "Offen"/"Unpaid" (`booking.payment.unpaid`). A pick closes the list and changes the table at
  once; the button shows the picked item. Its accessible name is "Zahlung: "/"Payment: " and the shown text
  (`booking.payment_filter_name`); its hover text and value are the shown text. Keys as egui's `ComboBox`: Space or
  Enter opens, the arrows move, Enter picks, Escape closes; when the list closes while the keyboard focus was on the
  button or in the list, the focus goes back to the button. Each item's id comes from the item, also for the frame that
  closes the list. The repeats of a held Enter or Space are dropped while the button or an item has the focus
  (`widgets/keys.rs`, `drop_presses`): the Enter that picked an item is still down when the focus is back on the
  button, and each repeat would open and close the list. A click beside the open list closes it and is none on the
  table (the page reads `Popup::is_any_open` before the controls, which covers every dropdown). The filter combines
  with the others (`Listing::payment`; a changed filter works the rows out again and scrolls to the top, as a status
  change does); the choice survives switching pages, not a restart. A customer's page has no payment filter, its
  listing is `Payment::All`.
- **Search:** the shared search field (`pages/table_page.rs` has the "new" button and the keys both table pages use),
  every word must be found in the customer's name, email or phone (also a deleted customer's), the title or the note,
  with the rules of the customers' search (`oh3_core::matches`, `customers.md`: folded as for sorting, phones by
  digits). Empty results: "Kein Status gewählt"/"No status selected" with no status ticked;
  "Keine Treffer"/"No matches" with a search text, a payment filter other than "Alle Zahlungen" or other statuses ticked
  than at the start (all five too); else, also with the start's statuses, "Keine anstehenden/vergangenen Buchungen" or "Noch keine Buchungen".
- **Table** (`widgets/table.rs`): columns Status (rank 0), Bezahlt/Paid (2), Datum/Date (0), Kunde/Customer (0), Titel/Title (3),
  Personen/People (4), Kalendereinträge/Calendar entries (1); the highest rank drops first in a narrow window: People, Title, Paid,
  Entries. In the app's default window (1200 × 800) all columns show, and Title and Entries are narrow:
  "Studio 1 08:00–09:00" is cut there (the user accepted this for the Paid column; the test harness at 1200 drops
  People already).
  - **Status** is the icon alone, in the middle of a column as wide as its title with the padding and the sort caret; the
    title stands in the middle too (`Column::centered`). The status name is the cell's hover text and the first part of
    the row's accessible name ("Bestätigt, Nicht bezahlt, Mi., 16.12.2026, …"; an icon with a name and no text, `Cell`).
  - **Paid** follows the status: a column as wide as its title with the padding and the caret (`Width::Fixed`), the title and
    the cell in the middle, sortable. A paid booking's cell is the euro icon alone (Phosphor `CURRENCY_EUR`), its name
    "Bezahlt"/"Paid" the hover text; an unpaid booking's cell has no icon, but its name "Nicht bezahlt"/"Unpaid"
    (`booking.unpaid`) is the hover text over the empty cell too. Both names are in the row's accessible name after the
    status ("Bestätigt, Bezahlt, Mi., 16.12.2026, …", "Bestätigt, Nicht bezahlt, …"). The cell of a cancelled row is weak.
    The order is unpaid first, then paid, ties as the other columns; every booking has a value. The table needed no change
    for the icon-less named cell: an icon with an empty glyph paints nothing and keeps its name.
  - **Date** is as wide as the widest date of the language (all weekdays and months, two-digit days; measured once per
    language and style, `pages/bookings/widths.rs`), so no date is cut. It reads "Di., 1.6.2027"/"Tue 1 Jun 2027".
  - **People** is as wide as its title with the padding and the caret. Customer, Title and Entries share the rest by
    the weights 2.2, 1.6 and 3.2 (least 100, 90 and 150); at 1200 × 800 "Änne Özdemir" shows uncut.
  - The order starts with the date: ascending for Upcoming and All, descending for Past (switching the period resets it).
    Ties go by day, the first start (none last) and the id, in either direction; a missing value comes last in both
    directions. A cancelled row is entirely weak. The Customer cell names a deleted customer "Name (gelöscht)". A pencil
    and a bin per row; a click opens the booking's page, the pencil its sheet.
  - Rows are computed again only when the booking list (`Directory::bookings_generation`), the customer list (names
    are searched and shown), today, the period, the status, the payment filter, the search text or the sort changed (`rows.rs`, `RowCache`).
- **State:** period, status, payment filter, search, sort and scroll survive switching pages, not a restart (`BookingsState`).
- **Keys**, while no sheet, dialog or popup is open: Cmd/Ctrl+N opens the new-booking sheet, Cmd/Ctrl+F focuses the search.

## The booking's page (`pages/booking_detail/`)
Opened by a click on a row of the table, on a card of the to-do panel (`todo-panel.md`), by "Zur Buchung"/"Open
booking" in an entry's sheet and by saving a new booking from the Bookings page or a customer's page (`Page::Booking`,
`navigation.md`). Top to bottom:
- **The way back**, "‹ Buchungen"/"‹ Bookings", to the table as it was left; "‹ Übersicht"/"‹ Overview" to the Overview
  when the page was opened from it (a card of the to-do panel, "Zur Buchung" in a sheet opened there); "‹ Anna Weber"
  to the customer's page when it was opened from that customer's page (a row of their bookings, or a new booking saved
  there; the customer's current name, cut with "…" where the row is short, named "Zurück zu Anna Weber"); "‹ Kunden" to
  the Customers while that customer is not in the lists yet or after they were deleted.
  Editing the booking's customer does not change it. When the booking leaves the app's list (it was deleted), the page
  of its way back opens by itself.
- **Header:** the booking's title, else its customer's name; beside it the status as a dropdown and, right after it, the checkbox
  "Bezahlt"/"Paid"; "Bearbeiten"/"Edit" (the sheet below) and "Löschen"/"Delete" (the same question as the table's bin). A page
  less than 823 pt wide has no room for all in a row (title at least 200 wide, status, checkbox, Edit and Delete, in German): Edit
  and Delete are in the row of the way back then, and the checkbox is under the status, left-aligned with it, so that the title
  keeps its room (the header is one row taller). The checkbox has the same id in both layouts, so the focus stays with it when a
  resize changes the layout. Tab goes from the status to the checkbox in both. A click beside an open list (the status, "Eintrag
  zuordnen") closes it and is none on what lies under it: the customer, the entries, the buttons after them, the day view.
- **Another status, and the paid checkbox, are saved at once** (`SaveBooking` with nothing else changed, `app/booking_changes.rs`)
  and shown at once, here, in the table and in the calendars (`Directory::set_status`, `Directory::set_paid`). If the save
  fails, the banner says so and the status or the flag is the old one again, also when no list follows. Of two quick changes of
  the same field the last one shows until it is answered, whatever list comes in between; if it fails too, the booking has the
  last value that was saved. A quick save carries what the page shows, so a pick of the other field that still waits is in it;
  if that save fails, the other field stays as picked. Because of that a failed save can still be stored: a status save that
  fails while a paid save sent after it succeeds stores the status after all, as the second one carried it, and the next list
  shows it despite the banner; the same holds the other way round. A paid change is never refused. Where the sheet would refuse a status (it
  would make a booking active and upcoming for a deleted customer), nothing is saved: the sheet opens with that status picked and
  the error (`Dialogs::open_refused_status`).
- **Facts:** the customer as a link to their page (`customers.md`; a deleted one is plain text with the mark),
  the long day label and the people, in a row that wraps; below it the note, up to three lines high, then it scrolls.
- **Entries:** a chip each, by start: the studio's dot, "10:00–12:00 Studio 1" and the type; a click opens its sheet. "Noch
  keine Kalendereinträge"/"No calendar entries yet" shows only when the app's list of bookings has none either: while the entries are still to come, or could not
  be read, the row says nothing. After the chips:
  - **"Neuer Eintrag"/"New entry"** (also Cmd/Ctrl+N): the entry sheet for this booking, on its day, in the first studio: today at
    the next full hour, on another day at 10:00, when the core hours begin. Disabled without studios.
  - **"Eintrag zuordnen"/"Link entry"** opens a list of the entries of the day that are in no booking (those that begin on it), by start:
    "10:00–12:00 Studio 1: Shooting" (the title, else the customer). If such an entry is for another customer, who is replaced
    by the booking's, "bisher Meier"/"currently Meier" stands under it. A click sends `LinkEntry` and closes the list, as Escape
    and a click beside it do. None: "Keine freien Kalendereinträge an diesem
    Tag"/"No unassigned calendar entries on this day"; while the day's entries are not known, the list says that instead.
  - **"Im Kalender zeigen"/"Show in calendar"** opens the Overview in the Day mode on the booking's date; the mode stays, as if
    the user had picked it. The studios of the booking's entries that the Overview's filter hides are shown again; the rest
    of the filter stays.
- **Day view** of all studios (`calendar.md`, "On a booking's page"): it fills the rest of the window; its grid is at least 300 pt
  high, and the whole page scrolls where that does not fit. What gains the keyboard focus comes into view.

## Booking sheet (`oh3-sheets/src/booking_sheet.rs`)
A modal on the shared `sheet_frame.rs` (width, scrolling, Enter, Escape, Tab, locking while saving as in `calendar.md`).
Title "Neue Buchung"/"New booking" or "Buchung bearbeiten"/"Edit booking". A new booking saved from the Bookings page
or a customer's page opens its page when the worker has answered (the flag `open_saved_booking` of `Dialogs`, handed on like an
entry's "Zur Buchung"); one saved from an entry's sheet goes to that sheet and opens no page, and an edit stays where it
is. The booking counts at once, before its list arrives (`Directory::set_booking` adds it without entries). Fields, top
to bottom:
- **Titel/Title** (first; focused on open, at most 100 characters, optional; Tab goes icon, Title, Customer): the label
  has an info icon (i) right of it:
  "Optional. Ohne Titel zeigt die Buchung den Namen des Kunden." on hover and, on click, tap or Space/Enter, in a popup under
  it (`oh3-sheets/src/info_icon.rs`; Escape closes the popup, not the sheet). While the field is empty it shows the
  customer picked as its placeholder (`CustomerPicker::known_name`: the name with "(gelöscht)" for a deleted customer,
  the name of one just added); none when no customer is picked or the customer is unknown. The placeholder follows a
  pick in the same frame (the pick asks egui for another pass, `request_discard`). The popup closes when the icon loses
  the keyboard focus, so Enter in the title saves; one opened by a click stays open.
- **Kunde/Customer:** the customer picker (`customers.md`), required. No customer: "Bitte einen Kunden wählen" once the user
  picked or tried to save. "Neuer Kunde …" opens the customer sheet above this one; the saved customer is the booking's.
- **Datum/Date:** the date button and month picker shared with the entry sheet (`oh3-sheets/src/fields.rs`,
  `date_field`); a new booking starts on today. While editing, a changed day shows under it "Der Kalendereintrag der
  Buchung zieht mit um."/"Die %{count} Kalendereinträge der Buchung ziehen mit um." (The booking's calendar entry moves
  along / The booking's %{count} calendar entries move along.), when the booking has entries. A save that cannot move an
  entry (a time the clock skips) fails like any save; the worker's text is shown.
- **Status:** the dropdown with icons, "Bestätigt" for a new booking.
- **Bezahlt/Paid:** a checkbox directly under the status, next in the Tab order; a new booking starts unticked, an edit shows the
  stored flag. A change of the flag alone is a change (Save sends it); ticking and unticking again is none. Enter does not save
  from it.
- **Personen/People** (a whole number 1 to 999, optional), **Notiz/Note** (at most 2000). Enter saves from People and Title,
  not from the Note or the icon.
- **Deleted customer:** a booking that is not cancelled and is today or later may not have a deleted customer ("Dieser
  Kunde ist gelöscht. Bitte einen anderen wählen."), unless the stored booking was already upcoming for the same
  customer (then it may stay so, and return to that state). Past or cancelled bookings keep their deleted customer. The
  error shows at once and blocks Save; it follows the draft of the previous frame. The rule is `oh3_core::refused_for_deleted` (ADR 0014), which
  the entry sheet asks too (`Directory::refuses`) and storage checks again.
- **Save** is disabled while the draft is invalid; an edit with no change closes without a command. The sheet stays open
  and locked until the worker answers; a failure shows "Die Buchung konnte nicht gespeichert werden." and the technical
  text, and keeps the input.
- **Delete** (editing only, left of Cancel) asks "Buchung löschen?"/"Delete booking?": "Die Buchung von %{customer} am
  %{date} wird gelöscht." (the customer and day the sheet opened with) and, with entries, "1 Eintrag verschwindet aus dem
  Kalender."/"%{count} Einträge verschwinden aus dem Kalender."; for a cancelled booking, whose entries are not in the
  calendar, "Auch der Kalendereintrag der Buchung wird gelöscht."/"Auch die %{count} Kalendereinträge der Buchung werden gelöscht." (Its calendar entries will be deleted
  too.) Cancel is the default. Confirming sends
  `ArchiveBooking(id, now)` and closes the sheet; the bin of a row asks the same.
- **From an entry** (`calendar.md`, "The booking"): "Neue Buchung …" in the entry sheet opens this sheet above it
  (`BookingSheet::add_for_entry`, `Preset`): the entry's day, its button disabled, and the entry's customer. The saved
  booking goes to the entry sheet (`saved_as`), which has it before the list of bookings comes. "Zur Buchung" in the entry
  sheet opens the booking's page.
- **Layers:** the customer sheet and the delete dialog sit above the booking sheet; a key in the frame one opens or after
  belongs to the upper layer (`sheet_frame.rs`, `blocked`).

## In the calendar
Entries of a booking show its status as an icon and in their accessible name, those of a requested one are paler with an
outline, and those of a cancelled one are in no calendar, only on the booking's page; they stay on the booking's day when dragged (`calendar.md`).

## Code
`crates/oh3-app/src/pages/bookings/`: `mod.rs` (the page, its columns and cells, also for a customer's page), `rows.rs`
(which bookings show and in which order, `Listing`, `RowCache`), `widths.rs`; `pages/table_page.rs` (the "new" button
and the keys of both table pages). In `crates/oh3-ui/src/`: `widgets/status_filter.rs` (the page's status filter, on `widgets/tick_list.rs`),
`widgets/payment_filter.rs` (its payment filter), `widgets/status_dropdown.rs` (the status on the sheet and the
booking's page), `booking_status.rs` (icons and names, `StatusSet`, `Payment`), `booking_text.rs` (people), `names.rs`
(customer and studio names). `pages/booking_detail/`: `mod.rs` (the page, its header and day view), `facts.rs`,
`entries.rs` (chips and buttons), `link.rs` (the list to link from), with `app/booking_changes.rs` (the quick saves: a
status, the paid flag or a link sent without a sheet; `Directory::set_paid` next to `set_status`) and
`app/booking_entries.rs` (whose entries are drawn). The sheet: `oh3-sheets/src/booking_sheet.rs` with
`booking_sheet/{logic,ids}.rs`, opened in `oh3-sheets/src/opening.rs`, deleted in `oh3-sheets/src/confirm.rs`
(`Target::Booking`). The store commands `SaveBooking`, `ArchiveBooking`, `LinkEntry` are in
`crates/oh3-ui/src/store.rs`. Tests in `pages/{bookings,booking_detail}/tests/` and
`oh3-sheets/src/booking_sheet/tests/`. Strings `booking.*` in `locales/app.toml`. Model:
`crates/oh3-core/src/{booking,upcoming}.rs`.
