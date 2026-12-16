# Idea: erase a customer for good, restore archived records

Not decided. Deleting a customer or a booking in the app only archives it (ADR 0014): the row stays in the database and
the app cannot show it, bring it back or remove it.

- **Erasing personal data (GDPR):** a customer may ask for their data to be removed. Today that needs the `sqlite3` CLI.
  Options: overwrite name, e-mail, phone and notes of the archived customer and keep the row, so past bookings stay
  countable; or delete the customer with all their bookings and entries. Titles and notes of bookings and entries can
  name the customer too. Copies outside the app (Time Machine, backups) are a separate matter.
- **How long to keep what:** invoices and bookings may have to be kept for years; which fields that covers is a question
  for the studio's tax adviser, not for the code.
- **Restoring:** a list of archived customers and bookings with "Restore". A customer's e-mail address may belong to
  someone else by then, and a booking's customer may be archived as well.

Open: whether erasing is needed before the first real data is entered, and who may do it.

Related: ADR 0014, `docs/safety.md`.
