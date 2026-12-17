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

Open: which of these the studio misses first in daily use.

Related: ADR 0014, `docs/features/customers.md`, `docs/features/bookings.md`; erasing and restoring customers:
`customer-erasure.md`; export and print: `calendar-extras.md`.
