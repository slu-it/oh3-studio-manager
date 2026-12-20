# 0025. To-do panel: unpaid bookings and bookings in editing

- **Status:** Accepted
- **Date:** 2026-12-20

## Context

The Overview's panel ([ADR 0017](0017-unpaid-list-and-way-back.md)) lists only the unpaid bookings. The studio's other
open work is the bookings in the status Editing ([ADR 0016](0016-payment-flag-and-editing-status.md)). Today these can
only be found with the Bookings page's filters (the idea "Editing todo shortcut" in
`docs/ideas/customer-and-booking-extras.md`). The sidebar's Overview row carries a pill with the unpaid count, which a
collapsed panel already shows.

## Decision

**One panel, two lists.** The panel keeps its place, width, shade, toggle, cards and way back (ADR 0017). Its title row
reads "Zu erledigen" / "To do". Below it, the height is split into two halves of equal height, always: "Offene
Zahlungen" / "Unpaid bookings" above, "Nachbearbeitung" / "Editing" below. A short list leaves its half free rather
than giving it to the other, so the second subheading never moves. Each subheading is smaller than the title (13 pt,
strong) and ends in its count, "(3)", left out at 0. Each list scrolls on its own; an empty one shows its own text.

**Which bookings in editing.** Status Editing, paid or not, past and future: `oh3_core::editing`. The order is the
unpaid list's (day, start of the first entry, id), so the longest waiting booking is on top. A booking that is unpaid
and in editing is in both lists. Its two cards have ids of their own (made from the list and the booking).

**The card in editing** is the unpaid card without the overdue rule. Editing has no due date, so the day is never in the
warning colour and the name never ends in ", Überfällig".

**Collapsed strip.** Its width is unchanged (69 pt). Under the expand button is one total, the bookings in either list
counted once (none at 0). Under that, the title turned to read from bottom to top. Both are painted; the button's name
carries them ("Zu erledigen aufklappen, 5 offen").

**Sidebar.** The Overview row's pill and the count in its name are removed: the strip shows what is open.

**Stored.** The open flag keeps its key `overview_unpaid_open`, so the user's choice carries over and `settings.ron`
from before reads the same.

## Alternatives

- Giving a short list's free room to the other list: rejected. The user wants fixed halves, so the second section
  stays in place.
- Two counts in the strip, or a wider strip with the title across: rejected for one total and a turned title in the
  same width.
- Keeping the pill, or a pill with the total: rejected; the collapsed strip shows it.

## Consequences

- ADR 0017's panel title, strip count and sidebar pill are replaced by this ADR; its way back, cards and layout stay.
- Each list gets half the height. At 800 × 500 about two cards show per list, and the rest scrolls.
- Strings move from `unpaid.*` to `todo.*`. The English count reads "5 open" instead of "5 unpaid".
- Human todo: the turned title's sharpness on a Retina screen.
