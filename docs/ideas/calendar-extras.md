# Idea: calendar and entry extras

Not decided. Left out of the first calendar round (2026-12-13) on purpose:

- **Recurring entries:** weekly repeats, with exceptions and "edit this one or all".
- **Drag between studios:** dropping an entry into another studio's column of the combined day view moves it there.
- **Scroll by itself while dragging:** the day and week grid scrolls on when a drag reaches its top or bottom edge;
  today the wheel scrolls during a drag.
- **Drag in month view:** moving a chip to another day, keeping its time.
- **Configurable core hours and time zone:** today 10:00–22:00 and Europe/Berlin are fixed in the code.
- **Multi-day and all-day entries:** an all-day strip above the time grid; entries that cross midnight.
- **Search:** find entries by customer, title or note.
- **Export and print:** a printable day or week plan; an iCalendar export of the full calendar (names, bookings).
  The public iCalendar feed per studio exists and shows the studio and the entry type (ADR 0026, amendment "entry types
  in the subscriptions").
- **Per-type icons:** a Phosphor icon per entry type, shown in the block.
- **Undo for deletes:** delete at once with an undo banner instead of a confirm dialog.
- **Type filter** (noted 2026-12-17, with the entry type patterns, ADR 0015): chips for the entry types beside the
  studio filter in the Overview, to show e.g. only the Fotoshootings; hidden as the studio chips hide, not stored.
- **Pattern legend** (noted 2026-12-17, ADR 0015): a small row under the calendar toolbar with each type's pattern
  swatch and name, so the mapping is visible without opening Configuration > Entry types.

Open: which of these the studio misses first in daily use.
