# 0028. Rest days ("Ruhetage")

- **Status:** Accepted
- **Date:** 2026-12-22

## Context

The studio is closed on some weekdays. The app did not know them: its calendars looked bookable on those days, and the
website offered them as free. The studio wants to set them, see them in its own calendars and have them blocked on the
website (Stefan, 2026-12-22). What has already happened must not look different afterwards, and an entry made on such a
day on purpose must stay possible.

## Decision

Decided with Stefan.

**The setting.** Zero or more weekdays, any set of them, also all seven; none by default. It is part of `Planning`
(ADR 0018) and lives in the database's `planning` row, so that every machine of the studio agrees.
- `oh3_core::RestDays` is a set of seven bits, bit 0 for Monday to bit 6 for Sunday, so 0 to 127. `RestDays` alone turns
  a weekday into its bit.
- **Migration 4** (the third after release 1.0, ADR 0019): `ALTER TABLE planning ADD COLUMN rest_days INTEGER NOT NULL
  DEFAULT 0 CHECK (typeof(rest_days) = 'integer' AND rest_days BETWEEN 0 AND 127)`. No table rebuild; the existing row
  gets 0 and keeps its people working and break, and every row of the other tables stays as it was. A stored value
  outside 0 to 127 (a file changed by hand) is `StorageError::InvalidRestDays { stored }`.
- **One weekday per command.** `StoreCommand::SetRestDay { day, rest }` names one day, and `Database::set_rest_day`
  changes its bit in one `UPDATE`, without reading the set first. Quick clicks, or a second app instance, cannot undo
  each other's change. The storage worker answers with the whole stored planning (`StoreEvent::Planning`), also after a
  failure, as for people and break (ADR 0008).

**The rule.** A date is a rest day when its weekday is selected **and** it is today (Berlin) or later
(`RestDays::applies(date, today)`). Past days never change. The weekdays selected now always apply; there is no history
of earlier settings. No entry or booking is ever changed or refused because of a rest day. The staffing rule (ADR 0018,
0023) does not read them.

**The Planning tab.** Below the steppers and their explanation: the label "Ruhetage" / "Rest days" and a dropdown with a
checkbox per weekday (Monday first, full names) that stays open while ticking, like the bookings' status filter.
- The button shows the short names in week order ("Mo, So"), "Keine" / "None" for the empty set, and "–", disabled,
  until the planning is known. Its accessible name is "Ruhetage: Montag, Sonntag".
- The explanation below it, weak: "An Ruhetagen ist das Studio geschlossen: Ab heute sind sie im Kalender grau und auf
  der Website für alle Studios gesperrt." / "The studio is closed on rest days: from today on they are grey in the
  calendar and blocked for all studios on the website."
- A tick applies at once, without a confirmation; the worker's answer replaces it, as for the steppers.

**The app's calendars** (Overview, studio pages, a booking's page).
- Day and week view: the whole column gets the existing `off_hours_fill`, edges included. Month view: the whole cell,
  also for days of the neighbouring months. Entries, the now line, clicks and drags work as before. Nothing is grey
  while the planning is unknown.
- A small weak label "Ruhetag" / "Rest day" is drawn only where it fits whole and left out otherwise; screen readers
  always get it.
  - Week view and a studio's own day view: in the day's header, after the date. Where it does not fit there but fits
    the column by itself, it stands on a second line under the date; both start where the date starts, and the pair is
    centred in the header row, which keeps its height. The whole row takes one place, so that a week never mixes both:
    after the date only if it fits there in every rest day's cell. The second line is needed because in the Overview's
    week, beside the to-do panel, the label does not fit after the date even in a 1600 pt window (seen in the real app).
  - Month view: right of the day's number; left out where "+N" takes that place.
  - Day view of all studios: in the toolbar's date, "Montag, 28. Dezember 2026 · Ruhetag". Without room only the date
    shows, and the label is its hover text. The toolbar has the same rows on a rest day as on any other day.
  - A booking's page has no date in its toolbar: the label goes into the toolbar row's note, after the cancelled note if
    there is one.

**The entry sheet.** A hint in the existing warning box, first in it; saving stays possible. Title "Ruhetag" / "Rest
day", line "Montag ist als Ruhetag eingestellt." / "Monday is set as a rest day." It shows for new and existing entries
of every type on a rest day, but not for an entry of a cancelled booking. An entry with a kept time over midnight counts
on each day it touches.

**The website page** (ADR 0026).
- A rest day is one neutral grey block (`--busy`, `--busy-text`) over all lanes and the whole window, with the text
  "Ruhetag" in German and "Closed" in English, also in the combined week view. The tooltip, the accessible name and the
  line a tap shows say the same word, without times.
- Today's block is cut at now, like the other blocks. Past days stay shaded, without a block.

**The JSON** stays version 3 and gets one field, always written: `"rest":[0,6]`, the selected weekdays with 0 for
Monday.
- In `busy`, a rest day in the range holds exactly `["00:00","24:00",i]` for each studio `i`. The bookings of that day
  are not in the file.
- A page still cached with the older script ignores `rest` and shows the day as booked: not free, and no error. The new
  page takes a missing `rest` as none and refuses a malformed one.

**The iCalendar files** (ADR 0026, amendment "subscribable calendars"). Each file gets one all-day event "Ruhetag" per
rest day in the range, before the timed events; `studios.ics` gets it once, not per studio.
- `DTSTART;VALUE=DATE` is the day and `DTEND;VALUE=DATE` the next one; the event is transparent; its `UID` is
  `<stem>-rest-<YYYYMMDD>@oh3-studio-manager`.
- **The bookings of a rest day stay in the `.ics`**, one event per entry as on any other day ("Studio 1: Fotoshooting";
  ADR 0026, amendment "entry types in the subscriptions") (Stefan's choice): the staff read them on their phones.

**The export delay.** A change of the rest days starts the 3 minutes before an export again, and is exported at exit
when it is still pending, like every other change (ADR 0026). It needs no wiring of its own: the change arrives as
`StoreEvent::Planning`.

**Worked cases** (Monday selected, unless said otherwise):

| Case | Result |
| --- | --- |
| Today is Monday | All of today is grey in the app, also its past hours; the website's block starts at now. Last Monday is unchanged. |
| Bound entry Sunday 23:00–23:45, break 30 | The JSON keeps Sunday 22:30–24:00; Monday holds only the full-day items. |
| The mirror: bound entry Monday 23:00–23:45, break 30 | Tuesday keeps 00:00–00:15, the person's break. |
| Entry Sunday 22:00–24:00 | No hint in the sheet: it does not touch Monday. |
| Kept entry Sunday 22:00 to Monday 01:00 | A hint for Monday. |
| Sunday and Monday selected | Two blocks and two all-day events, never one joined. |
| A weekday deselected | Its grey, blocks and events go, and its bookings show again. |

Alternatives:
- The days in `settings.ron`: the studio's machines would differ, as for the people working (ADR 0018).
- A command that carries the whole set: one made from a stale set would undo another click or another machine's change.
- A JSON version 4: a page cached with the old script accepts only version 3 and would show an error.
- One block per studio in its colour: it would read as every studio being booked, not as the studio being closed.
- A timed event in the `.ics`: it would look like a booking from midnight to midnight. No bookings there on rest days:
  the staff would miss them on their phones.
- "Rest day" as the English text on the website: a visitor needs to know that the studio is closed. The app itself says
  "Rest day", the name of the setting.
- Toggle chips or seven checkboxes on the Planning tab: seven controls for a setting that rarely changes; the dropdown
  shows the chosen days in one line.

Out of scope: single closed dates and holidays, rest days per studio, rest days in the month picker, a hint while
dragging an entry.

## Consequences

- **The public `.ics` files show bookings on rest days that the website page hides.** Anybody who subscribes to them
  sees "Studio 1: Fotoshooting" on a day the page only calls closed. The events say there what they say on any other
  day: the studio and the entry type.
- The schema is at version 4 and its diagram is regenerated. Release 1.2.0, the first with migration 4, closes the way
  back to 1.1.0 (`docs/releasing.md`); the pre-update backup (ADR 0024) is written before it.
- The setting has no history: a weekday selected today leaves the past as it was, and one deselected frees all its
  coming days at once.
- Restoring a backup from before migration 4 leaves no rest day selected, as the data was then: about 3 minutes later the
  website offers those days as free again, until they are ticked once more on the Planning tab.
- Midnight needs nothing new: "today" is a parameter of the rule, the calendar repaints every minute, and the website
  thread runs again on a new date.
