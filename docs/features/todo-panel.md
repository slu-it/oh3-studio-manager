# To-do panel on the Overview

A panel at the right of the Overview, titled "Zu erledigen" / "To do", holds two lists of bookings, each in its own half:
the bookings not yet paid, and the bookings in editing. Each has one card per booking, earliest first, and a click opens
the booking. Decisions: [ADR 0025](../adr/0025-todo-panel.md) (the two lists, the strip, no sidebar pill) on top of
[ADR 0017](../adr/0017-unpaid-list-and-way-back.md) (the panel, the cards, the way back); payment as a flag of every
booking and the status Editing: [ADR 0016](../adr/0016-payment-flag-and-editing-status.md).

## Behaviour
- **Where:** only on the Overview, at the window's right over its full height. It is 280 pt wide (the sidebar's width),
  not resizable, in the sidebar's shade, with egui's 1-pt line towards the page. The Overview's header and
  [calendar](calendar.md) take the width that is left. The panel never collapses by itself in a narrow window: at
  800 × 500 with the panel open the page keeps about 240 pt and the calendar's toolbar is clipped at the left edge
  ("Heute" and ‹ cut off); collapsed, it wraps without clipping. The user decided to keep it so and collapses the panel
  by hand (ADR 0017). At 1200 × 800 the toolbar wraps with the panel open ([calendar](calendar.md)).
- **Title row:** a 44 × 44 caret-right button that collapses the panel ("Zu erledigen zuklappen" / "Collapse to do" for
  screen readers), then the headline "Zu erledigen" / "To do" (body size, strong, cut with "…").
- **Two halves:** the height below the title row is split into two halves of the same height, always, 12 pt apart. A short or empty
  list leaves its half free, so the second section's subheading stays in place however long the first list is. Each
  half holds its subheading, then its own scroll area over the rest of the half:
  1. "Offene Zahlungen" / "Unpaid bookings";
  2. "Nachbearbeitung" / "Editing".

  A subheading is in small text (13 pt), strong, cut with "…", and ends in its list's count: "Offene Zahlungen (3)".
  The count is left out at 0.
- **Unpaid bookings:** unpaid and not cancelled, past and future (`oh3_core::unpaid`).
- **Bookings in editing:** status Editing ("Nachbearbeitung"), paid or not, past and future (`oh3_core::editing`). A
  booking that is unpaid and in editing has a card in both lists.
- **Order of both lists:** by day, then the start of the first entry (a booking without entries after those with),
  then id. A booking that leaves a list (marked paid, a status other than Editing, cancelled or archived) loses its card
  with the next list from the worker, or at once when that change is made on its page.
- **Cards:** under their subheading, scrolling, 8 pt apart, as wide as the panel's inner width (12 pt margin left and
  right, 8 pt top and bottom). A card has the page's background, so it stands out on the panel's shade, rounded corners
  and 10 pt of padding, and is at least 44 pt tall. Its lines, each cut with "…":
  1. the status icon, then the day ("Di., 1.6.2027" / "Tue 1 Jun 2027"). On an unpaid card the day is in the theme's
     warning colour while the booking is overdue: its day is before today (the Berlin date of the app's clock; today is
     not overdue). On a card in editing the day is always in the text colour;
  2. the customer ("Name (gelöscht)" / "Name (deleted)" for a deleted one);
  3. the title in weak text; without a title the line is left out and the card is shorter.

  Hovered or focused, a card gets the highlight colour; focused, also a ring in the selection stroke. A screen reader
  hears one button: "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting". An overdue unpaid card adds ", Überfällig" /
  ", Overdue" (a card in editing never does), and the title is left out when there is none.
- **Only cards near the view:** a list can hold years of old bookings. A card's height comes from its number of lines
  (two or three rows of body text), so it takes its room without its texts. Only the cards in view, and within two of
  their heights around it, are in the accessibility tree and take the focus (the next card below the view is there for
  Tab). Only those in view are laid out and painted. A focused card scrolled further away by the wheel loses the focus,
  as a table row does.
- **Open a booking:** a click, or Space or Enter on a focused card of either list, opens the booking's page. Its way back
  is the Overview (`Navigation::back()`: the button "‹ Übersicht" and the highlighted sidebar row, `navigation.md`). A
  held Enter presses nothing on the booking's page. In the frame where the card opens it, the booking's page would be
  drawn in the width beside the panel (at 1200 × 800 below its 823-pt switch, so with its actions in the row of the way
  back). The app asks egui to discard that frame and draw it again (`request_discard`), so the page shows without the
  panel from its first frame.
- **Empty:** a list without bookings shows a weak, wrapping text in its half: "Alle Buchungen sind bezahlt" / "All
  bookings are paid", or "Nichts in Nachbearbeitung" / "Nothing in editing".
- **Collapsed:** a strip in the same shade, as wide as a 44-pt button plus the margins and the line (69 pt), over the
  full height. At its top is the caret-left button. Under it, the total is centred in small text: the number of bookings
  in either list, each counted once; nothing shows at 0. Under that, the headline "Zu erledigen" / "To do" is turned by
  a quarter to read from bottom to top, in body text and the text colour, centred across the strip and clipped where the
  window is too low. The total and the headline are painted, not labels. A screen reader hears them in the button's
  name: "Zu erledigen aufklappen, 5 offen" / "Expand to do, 5 open" ("Zu erledigen aufklappen" / "Expand to do" at 0).
- **Sidebar:** the Overview's row has no count (ADR 0025 removed the pill of ADR 0017). Its name is "Übersicht".
- **Stored:** open or collapsed is kept in `settings.ron` under `overview_unpaid_open` (`true`/`false`; missing or any
  other value: open), the key of ADR 0017, so a stored choice carries over ([configuration](configuration.md)). Open on
  the first start.
- **Midnight:** the panel asks for a frame at the next full minute, so an unpaid card turns overdue at midnight without
  input.
- **Focus:** a card's id is made from its list and its booking. The keyboard focus stays with the booking when cards
  before it come or go, and a booking in both lists has two cards with ids of their own. The collapse and expand buttons
  share one id, so the focus stays on the button when it flips the panel. The panel counts for one id of the window
  either way (`skip_ahead_auto_ids(1)` on the other pages). So the page's widgets keep their ids when it comes or goes,
  also in a frame that shows a booking's page beside the panel because egui declined the discard (it allows a limited
  number of passes per frame).
- **Scroll position:** each list keeps its position while another page is shown. egui keeps it under the scroll area's
  fixed id salt (`unpaid_cards`, `editing_cards`). No test pins it; it holds as long as those ids do not change.

## Key bindings
Tab order: sidebar, panel (the collapse or expand button, then the unpaid cards, then the cards in editing), page.
Space or Enter on the collapse or expand button flips the panel once; the repeats of a held key do not flip it back.
Space or Enter on a focused card opens its booking.

## Code
`crates/oh3-app/src/todo_panel.rs` (panel, the two halves in `list()` with their gap `TODO_SECTION_GAP`, strip with
`turned_title()` and `TITLE_GAP`), `crates/oh3-app/src/todo_panel/card.rs` (a card, `card_name()`, and `Section`: which
list a card is in, its id prefix and whether overdue applies), tests under `crates/oh3-app/src/todo_panel/tests*`;
`crates/oh3-app/src/app/todo_lists.rs` (`TodoLists`: the ids of the unpaid list (`unpaid()`) and of the list in
editing (`editing()`), and the total of both lists, each booking counted once; worked out again only when
`Directory::bookings_generation()` changed); the wiring in `show_sides` (`crates/oh3-app/src/app/page_requests.rs`);
sizes `TODO_*` (with `TODO_SECTION_GAP`) and `CARD_PADDING` in `crates/oh3-app/src/style.rs`; the flag `todo_open`
(stored key `overview_unpaid_open`, `TODO_OPEN_KEY`) in `crates/oh3-ui/src/settings.rs`;
`oh3_core::{unpaid, editing, is_overdue}`; strings `todo.*` in `locales/app.toml`.
