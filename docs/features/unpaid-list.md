# Unpaid bookings on the Overview

A panel at the right of the Overview lists the bookings not yet paid, one card each, earliest first; a click opens the
booking. Decisions: [ADR 0017](../adr/0017-unpaid-list-and-way-back.md); payment as a flag of every booking:
[ADR 0016](../adr/0016-payment-flag-and-editing-status.md).

## Behaviour
- **Where:** only on the Overview, at the window's right over its full height, 280 pt wide (the sidebar's width), not
  resizable, in the sidebar's shade, with egui's 1-pt line towards the page. The Overview's header and
  [calendar](calendar.md) take the width that is left. The panel never collapses by itself in a narrow window: at
  800 × 500 with the panel open the page keeps about 240 pt and the calendar's toolbar is clipped at the left edge
  ("Heute" and ‹ cut off); collapsed, it wraps without clipping. The user decided to keep it so and collapses the panel
  by hand (ADR 0017). At 1200 × 800 the toolbar wraps with the panel open ([calendar](calendar.md)).
- **Which bookings:** unpaid and not cancelled, past and future (`oh3_core::unpaid`): by day, then the start of the first
  entry (a booking without entries after those with), then id. A booking marked paid, cancelled or archived loses its
  card with the next list from the worker, or at once when it is marked paid or cancelled on its page.
- **Title row:** a 44 × 44 caret-right button that collapses the panel ("Offene Zahlungen zuklappen" / "Collapse unpaid
  bookings" for screen readers), then the title "Offene Zahlungen" / "Unpaid bookings" (body size, strong, cut with "…").
- **Cards:** under the title, scrolling, 8 pt apart, as wide as the panel's inner width (12 pt margin left and right,
  8 pt top and bottom). A card has the page's background, so it stands out on the panel's shade, rounded corners and
  10 pt of padding, and is at least 44 pt tall. Its lines, each cut with "…":
  1. the status icon, then the day ("Di., 1.6.2027" / "Tue 1 Jun 2027"), the day in the theme's warning colour while
     the booking is overdue: its day is before today (the Berlin date of the app's clock; today is not overdue);
  2. the customer ("Name (gelöscht)" / "Name (deleted)" for a deleted one);
  3. the title in weak text; without a title the line is left out and the card is shorter.

  Hovered or focused, a card gets the highlight colour; focused, also a ring in the selection stroke. A screen reader
  hears one button: "Bestätigt, Di., 1.6.2027, Anna Weber, Shooting" plus ", Überfällig" / ", Overdue" when overdue,
  the title left out when there is none.
- **Only cards near the view:** the list can hold years of old bookings. A card's height comes from its number of lines
  (two or three rows of body text), so it takes its room without its texts; only the cards in view and within two of
  their heights around it are in the accessibility tree and take the focus (the next card below the view is there for
  Tab), and only those in view are laid out and painted. A focused card scrolled further away by the wheel loses the
  focus, as a table row does.
- **Open a booking:** a click, or Space or Enter on a focused card, opens the booking's page; its way back is the
  Overview (`Navigation::back()`: the button "‹ Übersicht" and the highlighted sidebar row, `navigation.md`). A held
  Enter presses nothing on the booking's page. The frame in which the card opened it would draw the booking's page in
  the width beside the panel (at 1200 × 800 below its 823-pt switch, so with its actions in the row of the way back):
  the app asks egui to discard that frame and draw it again (`request_discard`), so the page shows without the panel
  from its first frame.
- **Count in the sidebar:** the Overview's row ends in a pill with the number of unpaid bookings
  (`UnpaidList::len()`), none at 0, "999+" above 999. Its right edge is 12 pt (`TEXT_PADDING`) inside the row's
  highlight, which ends 8 pt before the row's end; the row's text is cut with "…" before it. Small text (13 pt) in
  `visuals.selection.bg_fill` on a pill of `visuals.selection.stroke.color` (the selected row's own highlight is
  `selection.bg_fill`, in which a pill of that colour would vanish; the pair is light on dark in the dark theme and
  dark on light in the light one), fully rounded, at least as wide as tall. The row's accessible name: "Übersicht, 3
  offen"/"Overview, 3 unpaid"; the plain name at 0; the row's id is the same either way.
- **Empty:** without unpaid bookings the panel shows "Alle Buchungen sind bezahlt" / "All bookings are paid" in weak
  text, wrapping.
- **Collapsed:** a strip in the same shade, as wide as a 44-pt button plus the margins and the line (69 pt), over the
  full height: the caret-left button at its top, under it the number of unpaid bookings in small text, centred; nothing
  at 0. The number is painted, not a label: a screen reader hears it in the button's name, "Offene Zahlungen
  aufklappen, 3 offen" / "Expand unpaid bookings, 3 unpaid" ("Offene Zahlungen aufklappen" / "Expand unpaid bookings"
  at 0).
- **Stored:** open or collapsed is kept in `settings.ron` under `overview_unpaid_open` (`true`/`false`; missing or any
  other value: open) ([configuration](configuration.md)); open on the first start.
- **Midnight:** the panel asks for a frame at the next full minute, so a card turns overdue at midnight without input.
- **Focus:** a card's id is made from its booking, so the keyboard focus stays with the booking when cards before it
  come or go. The collapse and expand buttons share one id: the focus stays on the button when it flips the panel. The
  panel counts for one id of the window either way (`skip_ahead_auto_ids(1)` on the other pages): the page's widgets
  keep their ids when it comes or goes, also in a frame that shows a booking's page beside the panel because egui
  declined the discard (it allows a limited number of passes per frame).
- **Scroll position:** one list, so its position is kept while another page is shown: egui keeps it under the scroll
  area's fixed id salt (`unpaid_cards`). No test pins it; it holds as long as that id does not change.

## Key bindings
Tab order: sidebar, panel (the collapse or expand button, then the cards), page. Space or Enter on the collapse or
expand button flips the panel once; the repeats of a held key do not flip it back. Space or Enter on a focused card
opens its booking.

## Code
`crates/oh3-app/src/unpaid_panel.rs` (panel, card, `card_name`), tests in `crates/oh3-app/src/unpaid_panel/tests.rs`
and `crates/oh3-app/src/unpaid_panel/tests/{card,open,strip}.rs` (a card's layout on its own; opening a booking and the
ids; the toggle and the strip);
`crates/oh3-app/src/app/unpaid_list.rs` (`UnpaidList`: the ids, worked out again only when
`Directory::bookings_generation()` changed); the wiring in `OH3App::show` (`crates/oh3-app/src/app.rs`); sizes
`UNPAID_MARGIN`, `UNPAID_STRIP_WIDTH`, `UNPAID_CARD_GAP`, `CARD_PADDING` in `crates/oh3-app/src/style.rs`; the flag in
`crates/oh3-app/src/settings.rs`; `oh3_core::{unpaid, is_overdue}`; strings `unpaid.*` in
`crates/oh3-app/locales/app.toml`.
