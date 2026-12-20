# 0017. Unpaid list on the Overview and the way back from a booking

- **Status:** Accepted; amended by [0025](0025-todo-panel.md) (panel title, two lists, strip total, no sidebar pill)
- **Date:** 2026-12-18

## Context

Since [ADR 0016](0016-payment-flag-and-editing-status.md) payment is a flag of every booking, and the only way to the
money still owed is the Bookings table's payment filter. The Overview, the start page, shows only the calendar. A
booking's page has one way back, to the table, and `docs/features/navigation.md` has no history; a booking opened from
the Overview would lead to a page the user did not come from. The panel's 44 pt buttons follow
[ADR 0009](0009-touch-ready-design.md).

## Decision

In `oh3-core`, toolkit-free and pure (no store, no migration): `unpaid(bookings)` and `is_overdue(day, today)`;
`Navigation` remembers the origin of a booking's page. In `oh3-app`: the panel, the way back and the sidebar's count.

**Which bookings.** Unpaid and not cancelled, past and future, ascending by day, then the start of the first entry (a
booking without entries after those with), then id: the tie rule of the Bookings table. Old Done bookings from before
migration 6 show too; the user ticks them off, there is no data change. Overdue is a day before today (the Berlin date
of the app's clock); today is not overdue (`is_overdue` is the complement of `is_upcoming`).

**Panel.** Only on the Overview, at the window's right over its full height, 280 pt (the sidebar's width) in the
sidebar's shade. A title row with a 44 × 44 caret-right collapse button left of "Offene Zahlungen" / "Unpaid bookings";
scrolling cards with 8 pt gaps; when empty "Alle Buchungen sind bezahlt" / "All bookings are paid". Collapsed, it is a
strip as narrow as a 44 pt button plus margins, with a caret-left button and the count below it (none at 0). Open or
collapsed is stored in `settings.ron`, open on the first start; the panel never collapses by itself in narrow windows.
Tab order: sidebar, panel, page.

**Card.** Status icon and date ("Di., 1.6.2027", in the theme's warning colour when overdue), the customer ("Name
(gelöscht)" for a deleted one), the title in weak text or the line left out; each line is cut with "…". One button
for screen readers, named "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting" plus ", Überfällig" when overdue;
click, Space or Enter opens the booking.

**Way back.** `Navigation::go` for a booking's page: opened from the Overview, the way back is the Overview; opened
from a customer's page, it is that customer's page; from another booking's page, it stays as it was (so a customer
origin carries over); from any other page it is the Bookings. `Navigation::back()` reads it (Overview, a customer's page
or Bookings). With the Overview as origin the back button reads "‹ Übersicht" / "‹ Overview" and opens the Overview, the
sidebar highlights "Übersicht", and a deleted booking opens the Overview instead of the Bookings. With a customer as
origin it reads "‹ <the customer's current name>" (cut with "…" where the row is short; named "Zurück zu <name>"; "‹
Kunden" while the lists are loading and the customer is not in them), opens the customer's page, the sidebar highlights
"Kunden", and a deleted booking opens the customer's page. Changing the booking's customer does not change the origin.
`Navigation::customers_changed` turns an origin customer who is gone or deleted into the Customers page, whatever page
is open. "Im Kalender zeigen" is unchanged. This is the one exception to "no history" in navigation: one remembered
page, not a stack.

**Sidebar.** The "Übersicht" row shows the count of unpaid bookings as a pill (none at 0), named "Übersicht, 3 offen".

## Alternatives

- A way back to every origin (a history): rejected for now, kept as an idea.
- Collapsing the panel automatically in narrow windows: rejected, the user decides by the button.

## Consequences

- A booking opened from a customer's page leads back to that customer, not to the Bookings table (third origin, still
  one remembered page).
- The calendar on the Overview loses 280 pt while the panel is open: about 590 pt remain at 1200 × 800, where its
  toolbar wraps into two rows of buttons and the range label a row of its own (collapsed: one row of buttons and the
  label below). At 800 × 500 with the panel open the page keeps about 240 pt and its toolbar is clipped at the left
  edge ("Heute" and ‹ cut off); collapsed, it wraps without clipping. Measured in the real app; the user decided to keep
  it so: no automatic collapse, the user collapses the panel by hand in a narrow window.
- The owed money is one look away; the old way (payment filter) stays.
- The "no history" rule of `docs/features/navigation.md` gets one exception (described there and in
  `docs/features/todo-panel.md`).
