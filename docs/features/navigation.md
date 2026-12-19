# Navigation

## Behaviour
- With an open database the window shows a sidebar (left, 280 pt, a shade apart from the content's background,
  scrolls when taller than the window; a strip right of the rows is kept for the scroll bar, which shows while
  the rows overflow and never covers a chevron) and the open page (right, 24 pt margin left and right, 20 pt top
  and bottom). With a failed startup only the error screen shows
  (`main-window.md`).
- Sidebar entries, top to bottom: "Übersicht"/"Overview", "Buchungen"/"Bookings", "Kunden"/"Customers", "Studios",
  "Einstellungen"/"Configuration". Top-level rows are 48 pt tall.
- **Unpaid count:** while bookings are unpaid, the Overview's row ends in a pill with their number (`unpaid-list.md`).
- **Accordion:** at most one submenu is open.
  - Clicking a top-level label opens its page and expands its submenu, collapsing the other. Overview, Bookings and Customers
    have no submenu and no chevron; clicking any collapses any open one (`Page::Bookings` and `Page::Customers` belong to no
    section).
  - Studios and Configuration have a chevron at the right end (own 48 × 48 hit area). It only toggles the submenu
    (opening it collapses the other) and never changes the page. It points right when collapsed, down when expanded;
    its accessible name is "Studios aufklappen"/"Expand Studios", "… zuklappen"/"Collapse …".
- **Studios submenu:** one 44-pt row per studio, in the order the storage worker confirmed: a leading slot as wide as
  the add row's plus with a 10-pt dot in the studio's colour centred in it, then, 8 pt after the slot, the name,
  truncated with "…" in the remaining width. No other row has a dot. A row opens the studio's detail page. After the
  last studio (also with none) comes "Studio hinzufügen"/"Add studio": 44 pt, a plus icon (centred in the same slot) and
  the text (starting where the studio names do), both in the accent colour (`visuals.hyperlink_color`). It opens the
  new-studio sheet (`studios.md`); the page does not change and the row is never selected.
- **Configuration submenu:** three rows, one per tab, in this order: "Darstellung"/"Display", "Eintragsarten"/"Entry
  types", "Planung"/"Planning"; each opens the Configuration page on that tab (`ConfigTab::{Display, EntryTypes,
  Planning}`, all in the Configuration section, so the submenu stays expanded).
- **Selection:** the open page's row is highlighted (`visuals.selection`; a studio's row on its detail page, the tab's
  row on Configuration; a booking's page: the row of its way back, Overview when it was opened from the Overview,
  Customers when it was opened from a customer's page, else Bookings). A section row is highlighted instead only while
  the submenu holding that row is collapsed. Rows highlight on hover; AccessKit sees each row as a button with its
  selected state.
- **Pages:** each starts with a header: the title (28 pt, wraps) on the left, page actions right-aligned (a studio's
  page: Edit and Delete). Overview: "Übersicht"/"Overview", then the calendar of all studios (`calendar.md`) and at
  the right the panel of unpaid bookings (`unpaid-list.md`). Studios:
  "Studios" (the list of all studios with open, edit, delete and add, `studios.md`). Bookings:
  "Buchungen"/"Bookings" with "Neue Buchung"/"New booking" (the controls, the search field and the table, `bookings.md`).
  A booking (`Page::Booking`, "The booking's page" in `bookings.md`): the way back ("‹ Buchungen"/"‹ Bookings",
  "‹ Übersicht"/"‹ Overview" or "‹ Anna Weber", the customer it was opened from), then its
  title with the status, the paid checkbox, Edit and Delete, its data, its entries and the day view.
  Customers: "Kunden"/"Customers" with "Neuer Kunde"/"New customer" (the search field and the table, `customers.md`).
  A customer (`Page::Customer`, "The customer's page" in `customers.md`): the way back ("‹ Kunden"/"‹ Customers"), the name with
  New booking, Edit and Delete, the contact data and notes, and under them the bookings and the entries (their own and
  their bookings'). Studio detail: the studio's name, after a dot in its colour, then the studio's calendar (`calendar.md`); both calendars share
  their date; each keeps its own mode and zoom.
  Configuration: "Einstellungen"/"Configuration" (its tab control switches between the tabs, `configuration.md`).
- **Deleted studio, booking or customer:** when the confirmed studio list no longer contains the open studio, the Studios page
  opens; when the confirmed bookings no longer contain the open one, its way back, the Overview, the customer's page or
  the Bookings page (`Navigation::bookings_changed`); when the
  customer list no longer has the open customer, or has them flagged `archived` (deleted customers stay in the list), the
  Customers page (`Navigation::customers_changed`), which also turns a way back to such a customer into the Customers
  page, whatever page is open.
- **A booking's page** belongs to the row of its way back, which stays highlighted: "Buchungen"/"Bookings",
  "Übersicht"/"Overview" when the page was opened while the Overview was open, or "Kunden"/"Customers" when it was
  opened from a customer's page. Ways to it: a row of the Bookings table, a row of a customer's bookings, a card of the
  unpaid panel, "Zur Buchung"/"Open booking" in an entry's sheet, and saving a new booking from the Bookings page or a
  customer's page. Ways from it: the button above the title
  (`Navigation::back()`: "‹ Buchungen", named "Zurück zu Buchungen"/"Back to Bookings" for screen readers, which opens
  the table as it was left; or "‹ Übersicht", named "Zurück zur Übersicht"/"Back to Overview", which opens the Overview;
  or "‹ Anna Weber", named "Zurück zu Anna Weber"/"Back to Anna Weber", the customer's current name, cut with "…" so
  that it never pushes Edit and Delete out of the row, which opens that customer's page, or "‹ Kunden" while the
  customer is not in the lists yet or after they were deleted; the button keeps its id) and "Im Kalender zeigen"/"Show in calendar", which opens
  the Overview.
- **A customer's page** belongs to the row "Kunden"/"Customers", which stays highlighted. Ways to it: a row of the
  Customers table, the customer on a booking's page (a deleted one stays plain text), the way back of a booking's page
  opened from it ("‹ Anna Weber"), also by itself when that booking is deleted. Ways from it: the button above the
  name (`pages::back_button`, "Zurück zu Kunden"/"Back to Customers") to the table, a row of its bookings (the booking's
  page, whose way back is this customer) and a row of its entries (the Overview in the Day mode on that date, with the
  entry's sheet). There is no history: the way back always opens the table, also when the page was reached from a
  booking. The exceptions are a booking's page opened from the Overview, whose way back is the Overview, and one opened
  from a customer's page, whose way back is that customer (ADR 0017).
- **Startup:** Overview, all submenus collapsed. Navigation is not persisted.

## Key bindings
Rows and chevrons take keyboard focus like buttons; Space/Enter activates the focused one. In the studio sheet Enter
saves (when the name is valid and no swatch or button has the focus) and Escape cancels; in the delete dialog Escape
cancels and Enter does nothing (`studios.md`; the entry type sheet and dialog behave the same, `entry-types.md`).

## Code
`crates/oh3-core/src/navigation.rs` (model), `crates/oh3-app/src/sidebar.rs`, `crates/oh3-app/src/style.rs`,
`crates/oh3-ui/src/style.rs`, `crates/oh3-app/src/pages/`;
strings `nav.*` in `locales/app.toml`. Design: ADR 0009.
