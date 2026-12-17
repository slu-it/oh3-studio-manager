# Idea: dialog role for the modals

Not decided. egui's `Modal` reports no Dialog or AlertDialog role named by its title, so a screen reader does not
announce any of the sheets (studio, entry type, entry, booking, customer) or the delete confirmations as a dialog. All of them would
profit.

A fix needs an AccessKit node (role Dialog or AlertDialog, labelled with the title) on the modal's area. The titles
stay plain labels until then, so the page heading remains the only Heading in the window.

Related: ADR 0009 (forms and confirmations), `docs/features/studios.md`, `docs/features/entry-types.md`,
`docs/features/calendar.md`, `docs/features/bookings.md`, `docs/features/customers.md`.
