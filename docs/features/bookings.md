# Bookings

The Bookings page lists what customers booked: a period switch, a status filter and a search field over a sortable table,
and a sheet to add and edit a booking. Deleting archives (ADR 0014). A booking belongs to one customer and one day and
has a status, an optional number of people, a title and a note, and any number of calendar entries, which are put into it
in the entry sheet (a booking without entries shows "Noch keine Termine"/"No entries yet"). Past bookings keep the customer's name, also after the
customer was deleted.

## Behaviour
- **Sidebar and page:** the row "Buchungen"/"Bookings" sits between Overview and Customers, has no chevron and no submenu
  (`navigation.md`, `Page::Bookings`). The header has "Buchungen"/"Bookings" and "Neue Buchung"/"New booking". Below it
  come the controls (period segmented control "Anstehend/Vergangen/Alle", the status dropdown "Alle Status" and the
  statuses; in a narrow window the dropdown wraps below the control), the search field and the table.
- **Period:** "Anstehend"/Upcoming is the start: bookings of today and later (`oh3_core::is_upcoming`); "Vergangen"/Past:
  before today; "Alle"/All. Today is the Berlin date of the app's clock; the page asks for a frame every minute so the
  lists move on at midnight.
- **Status filter** (`widgets/status_dropdown.rs`): "Alle Status"/"All statuses", then Requested, Confirmed, Paid, Done,
  Cancelled, each with its icon (`booking_status.rs`: Angefragt question mark, Bestätigt check, Bezahlt euro,
  Abgeschlossen chequered flag, Storniert prohibition sign).
- **Search:** the shared search field (`pages/table_page.rs` has the "new" button and the keys both table pages use),
  every word must be contained in the customer's name (also a deleted customer's), the title or the note, ignoring
  case (`oh3_core::matches`). Empty results: "Keine Treffer"/"No matches" with a search text or a status;
  else "Keine anstehenden/vergangenen Buchungen" or "Noch keine Buchungen".
- **Table** (`widgets/table.rs`): columns Status (rank 0), Datum/Date (0), Kunde/Customer (0), Titel/Title (3),
  Personen/People (4), Termine/Entries (1); the highest rank drops first in a narrow window.
  - **Status** is the icon alone, in the middle of a column as wide as its title with the padding and the sort caret; the
    title stands in the middle too (`Column::centered`). The status name is the cell's hover text and the first part of
    the row's accessible name ("Bestätigt, Mi., 16.12.2026, …"; an icon with a name and no text, `Cell`).
  - **Date** is as wide as the widest date of the language (all weekdays and months, two-digit days; measured once per
    language and style, `pages/bookings/widths.rs`), so no date is cut. It reads "Di., 1.6.2027"/"Tue 1 Jun 2027".
  - **People** is as wide as its title with the padding and the caret. Customer, Title and Entries share the rest by
    the weights 2.2, 1.6 and 3.2 (least 100, 90 and 150); at 1200 × 800 "Änne Özdemir" and "STUDIO 1 14:00–16:00" show uncut.
  - The order starts with the date: ascending for Upcoming and All, descending for Past (switching the period resets it).
    Ties go by day, the first start (none last) and the id, in either direction; a missing value comes last in both
    directions. A cancelled row is entirely weak. The Customer cell names a deleted customer "Name (gelöscht)". A pencil
    and a bin per row; the pencil and a click open the sheet.
  - Rows are computed again only when the booking list (`Directory::bookings_generation`), the customer list (names
    are searched and shown), today, the period, the status, the search text or the sort changed (`rows.rs`, `RowCache`).
- **State:** period, status, search, sort and scroll survive switching pages, not a restart (`BookingsState`).
- **Keys**, while no sheet, dialog or popup is open: Cmd/Ctrl+N opens the new-booking sheet, Cmd/Ctrl+F focuses the search.

## Booking sheet (`dialogs/booking_sheet.rs`)
A modal on the shared `sheet_frame.rs` (width, scrolling, Enter, Escape, Tab, locking while saving as in `calendar.md`).
Title "Neue Buchung"/"New booking" or "Buchung bearbeiten"/"Edit booking". Fields, top to bottom:
- **Kunde/Customer:** the customer picker (`customers.md`), required. No customer: "Bitte einen Kunden wählen" once the user
  picked or tried to save. "Neuer Kunde …" opens the customer sheet above this one; the saved customer is the booking's.
- **Datum/Date:** the date button and month picker shared with the entry sheet (`dialogs/fields.rs`, `date_field`); a new
  booking starts on today. While editing, a changed day shows under it "Der Termin der Buchung zieht mit um."/"Die %{count}
  Termine der Buchung ziehen mit um." (The booking's entry moves along / The booking's %{count} entries move along.),
  when the booking has entries. A save that cannot move an entry (a time the clock skips) fails like any save; the worker's
  text is shown.
- **Status:** the dropdown with icons, "Bestätigt" for a new booking.
- **Personen/People** (a whole number 1 to 999, optional), **Titel/Title** (focused on open, at most 100 characters),
  **Notiz/Note** (at most 2000). Enter saves from People and Title, not from the Note.
- **Deleted customer:** a booking that is not cancelled and is today or later may not have a deleted customer ("Dieser
  Kunde ist gelöscht. Bitte einen anderen wählen."), unless it was already exactly that when the sheet opened (then it
  may stay, and return to that state). Past or cancelled bookings keep their deleted customer. The error shows at once
  and blocks Save; it follows the draft of the previous frame (`booking_sheet/logic.rs`).
- **Save** is disabled while the draft is invalid; an edit with no change closes without a command. The sheet stays open
  and locked until the worker answers; a failure shows "Die Buchung konnte nicht gespeichert werden." and the technical
  text, and keeps the input.
- **Delete** (editing only, left of Cancel) asks "Buchung löschen?"/"Delete booking?": "Die Buchung von %{customer} am
  %{date} wird gelöscht." (the customer and day the sheet opened with) and, with entries, "1 Termin verschwindet aus dem
  Kalender."/"%{count} Termine verschwinden aus dem Kalender."; for a cancelled booking, whose entries are not in the
  calendar, "Auch der Termin der Buchung wird gelöscht."/"Auch die %{count} Termine der Buchung werden gelöscht." (Its entries will be deleted
  too.) Cancel is the default. Confirming sends
  `ArchiveBooking(id, now)` and closes the sheet; the bin of a row asks the same.
- **From an entry** (`calendar.md`, "The booking"): "Neue Buchung …" in the entry sheet opens this sheet above it
  (`BookingSheet::add_for_entry`, `Preset`): the entry's day, its button disabled, and the entry's customer. The saved
  booking goes to the entry sheet (`saved_as`), which has it before the list of bookings comes. "Zur Buchung" in the entry
  sheet opens this page with the booking's edit sheet, also for a booking the page's period or filter hides.
- **Layers:** the customer sheet and the delete dialog sit above the booking sheet; a key in the frame one opens or after
  belongs to the upper layer (`sheet_frame.rs`, `blocked`).

## In the calendar
Entries of a booking show its status as an icon and in their accessible name, those of a requested one are paler with an
outline, and those of a cancelled one are in no calendar; they stay on the booking's day when dragged (`calendar.md`).
