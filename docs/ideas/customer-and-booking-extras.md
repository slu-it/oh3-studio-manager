# Idea: customer and booking extras

Not decided. Left out of the customers-and-bookings round (2026-12-16) on purpose:

- **Merge two customers:** the same person is in the list twice (the sheet only warns about the same name or phone). One of
  them takes over the other's bookings and standalone entries, and the other is archived. To decide: which email, phone
  and notes stay, and what happens to a past booking that shows the name of the one that goes. The rule that a deleted
  customer gets nothing upcoming (ADR 0014) does not stand in the way: everything moves before the other is archived.
- **Photographers on a booking:** who shoots, as names or as a list of people of their own, shown in the table and on the
  calendar blocks. With such a list the calendar could warn when somebody is booked twice at the same time.
- **Services and prices on a booking:** what was booked (studio times, a photo shoot, extras) with a price each and a sum. This
  borders on offers and invoices, so first: which program writes those today, and what would this one have to hand over?

- **Editing todo shortcut:** done by the Overview's to-do panel (ADR 0025), which lists every booking in
  Nachbearbeitung/Editing. Still an idea: an "Offen" period on the Bookings page that lists them in the table.
- **Paid in the calendar:** a euro mark on the calendar blocks (and month chips) of paid bookings. Not wanted for now; the
  Paid column and the payment filter on the Bookings page are all that shows it.
- **To-do panel extras** (ADR 0025): the day of a booking in editing in the warning colour once its shoot is more than
  some days ago; folding one section away on its own; a short list giving its free half to the other; more lists (e.g.
  requested bookings to confirm).
- **Unpaid panel extras** (ADR 0017, `docs/features/todo-panel.md`): a "Bezahlt" checkbox on each card, saved at once
  as on the booking's page, so a payment is ticked off without leaving the Overview; the panel collapsing by itself (or
  floating over the calendar) in narrow windows, where it clips the Overview's toolbar at 800 × 500 (decided for now:
  the user collapses it by hand); a start date before which bookings never show, for old Done bookings from before the
  paid flag; a way back from a booking's page to every page it was opened from (a studio's page), not only the
  Overview and a customer's page (ADR 0017).

Open: which of these the studio misses first in daily use.

Related: ADR 0014, `docs/features/customers.md`, `docs/features/bookings.md`; erasing and restoring customers:
`customer-erasure.md`; export and print: `calendar-extras.md`.
