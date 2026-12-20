# Website calendar extras (not decided)

Ideas around the public availability calendars (ADR 0026) that step 1 left out. None of them is decided.

- **Upload** (the next step): copy the changed files of `<data folder>/website/` to the website after each run (SFTP,
  WebDAV or an HTTP endpoint of the website). Needs an ADR (network, credentials stored in the Keychain, `safety.md`),
  a setting for the target and a status on the Website tab. Possibly an upload at exit, since step 1 makes nothing then.
- **Detailed private feed for the team:** an iCalendar subscription with customers, booking names and entry types,
  for the studio's people. The website has no safe place for it (a secret URL on a public web space is only obscure);
  it needs a server of its own, e.g. if the data ever moves to one.
- **Subscribe buttons on the website:** per studio a `webcal://` link (Apple, desktop Outlook) and a Google link
  (`https://calendar.google.com/calendar/r?cid=webcal://…`) beside the calendar page; work on the website, not in the
  app (the feature page "website calendar" lists the links).
- **Per-studio opt-in:** a checkbox "Auf der Website zeigen" in the studio sheet (a migration with a column, default off
  or on), for a studio that is not rented out.
- **Studio heading or colour in the page:** a heading or an accent from the app (the names on the busy blocks are
  decided: ADR 0026, amendment).
- **Dark mode:** a variant by `prefers-color-scheme`, if the website switches to dark.
- **Configurable hours:** the 10:00–22:00 window as a setting, or per studio (opening hours).
- **Refetch while open:** the page fetches its JSON again every few minutes or when it becomes visible again.
- **Rounding:** busy times rounded outward to the quarter hour (decided against for step 1: exact minutes).
- **A "now" line** in today's column.
- **A bookable hint:** free slots linking to the website's booking form with the date and time filled in.
