# 0013. Calendar time and bookings: UTC instants, Europe/Berlin wall clock, jiff with a bundled tzdb

- **Status:** Accepted
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`).
- Amended 2026-12-16 by [0014](0014-customers-bookings-archiving.md): the table is `calendar_entries` and its index
  `entries_by_start`; the range read leaves out entries of cancelled and archived bookings; the day of the new bookings
  is a civil date stored as text, not an instant; `CustomerId` and `BookingId` read the clock and OS randomness too.
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 3 is folded into one baseline
  migration; the schema version restarted at 1.
- **Date:** 2026-12-13

## Context

The calendar books studios by the quarter hour. The studio is in Berlin and so are its users; the app runs on macOS
and Linux, whose zone settings and zoneinfo files may differ or be missing. Bookings must mean the same instant on
every machine, and the tests must give the same results on every OS and in any `TZ`.

Measured in the P0 spike (jiff 1.1.1, programs in the round's scratch folder):
- `jiff = { version = "1.1.1", default-features = false, features = ["std", "tzdb-bundle-always"] }` opens no
  zoneinfo file (strace: 0 opens of `zoneinfo`/`localtime`) and works with `TZDIR=/nonexistent TZ=Asia/Tokyo`. With
  default features jiff reads `/usr/share/zoneinfo`. Cost: about +0.5 MB on a stripped release binary; the bundled
  data is 207 KB, frozen at jiff-tzdb 1.0.0.
- `TimeZone::to_timestamp` on a wall-clock time is jiff's "compatible" rule: 2026-03-29 02:30 (does not exist) is
  03:30+02:00, 2026-10-25 02:30 (happens twice) is the earlier 02:30+02:00. 2026-03-29 is 82 800 s long, 2026-10-25
  90 000 s.
- jiff has no 24:00; adding months to a date clamps and is not associative (31 Jan + 1 month + 1 month = 28 Mar, + 2
  months = 31 Mar); `Date::constant` and `+`/`-` on jiff values panic on overflow.
- ISO weeks: 2026-12-31 and 2027-01-01 are 2026-W53; 2020-12-31 and 2021-01-03 are 2020-W53.

Read: Berlin's DST switches happen at 02:00 → 03:00 (spring) and 03:00 → 02:00 (autumn), so only the hour from 02:00
to 03:00 is ever missing or repeated.

## Decision

- A booking's time is a half-open `TimeRange [start, end)` of `jiff::Timestamp`s, end after start. Storage keeps both
  as UTC Unix seconds (`as_second()`); nothing stores a local time or an offset.
- Storage (migration 3, `features/data-storage.md`): `bookings.starts_at` and `ends_at` are `INTEGER` UTC Unix
  seconds (whole seconds; a fraction is truncated) with `CHECK (typeof(…) = 'integer')`, `ends_at > starts_at` and
  `ends_at - starts_at <= 90000`: a booking lies within one Berlin day, at most 25 hours on the fall-back day. A read
  for a range [start, end) takes every booking with `starts_at < end AND ends_at > start`, so bookings that only
  touch it are left out, ordered by `starts_at, id`. Because no booking lasts longer than 25 hours, the read adds
  `starts_at > start - 90000` (`MAX_ENTRY_SECONDS`): the index `bookings_by_start (starts_at)` is searched between
  both bounds instead of walking the whole history before the range's end (a test checks the query plan). Reading
  turns the seconds back with `Timestamp::from_second` and checks the details again; a row that fails is
  `StorageError::InvalidEntry`.
- The calendar's zone is Europe/Berlin, fixed, never the OS zone: `berlin()` (private to `oh3-core`; the rest of the app gets instants and dates, `at` and `local`) from jiff's tzdb compiled into
  the binary (features above), the same rules on every OS and in tests. Updating the rules means updating jiff.
- The calendar is drawn on the Berlin wall clock with a 15-minute grid: `Quarter` 0..=96 (96 = 24:00, only as an end),
  `at(date, quarter)` and `local(ts)`. A wall-clock time in the spring-forward gap is read one hour later, one in the
  repeated autumn hour as the earlier instant (jiff's "compatible"). The studio's hours never touch 02:00–03:00, so
  this is about correctness at the edges, not daily use. On the fall-back day a booking in the repeated hour is drawn
  once, at its wall-clock position (`clip_to_day`). Reading such a booking back through a draft
  (`EntryDraft::from_entry`, then `validate`) takes its times as the first hour, so it would move one hour
  earlier; pinned by a test in `oh3-core`. The booking sheet does not take that path for an untouched time: an edit
  that leaves date, start and end as they opened sends the stored `TimeRange` as it is, which also keeps times off
  the 15-minute grid and bookings across midnight (the sheet shows them floored and cut at 24:00); a save of an
  edit that changed nothing sends no command at all.
- A booking lies within one Berlin day: the draft (`EntryDraft`) holds one date and two quarters, and `validate()`
  refuses an end that is not after the start (also when DST makes both the same instant, e.g. 02:00–03:00 on
  2026-03-29) and a start at 24:00. This rule lives in `oh3-core`, not in the views.
- `oh3-core` reads no clock for the calendar: "now" and "today" are parameters. Only the ids' `new()` read the clock
  and OS randomness (ADR 0011): `StudioId`, `EntryId`, `EntryTypeId`.
- The five seed booking types (Fotoshooting, Mietstudio, All-You-Can-Shoot, Blockiert, Event) have fixed UUIDv7 ids
  (`SEED_ENTRY_TYPES`): the timestamp of 2026-12-13 00:00:00 UTC and a counter 1 to 5 in the random part. The
  migration inserts exactly these, so every database has the same ids for them.
- Production code uses `Date::new` and `checked_*`, never `Date::constant` or `+`/`-` on jiff values. Months are
  navigated from the 1st of the month, the day then clamped to the target month. Times past jiff's range saturate:
  the outermost days (-9999-01-01, 9999-12-31) have no Berlin midnight and get an empty day range at the first or
  last instant; the calendar view stays put instead of moving past them.

Alternatives:
- `chrono` + `chrono-tz`: also bundles the tzdb, but two crates, and its DST handling returns `LocalResult` at every
  call site instead of one documented rule.
- jiff with default features: reads the OS zoneinfo, so results depend on the machine (and fail where it is missing).
- Storing local wall-clock times: readable, but ambiguous in the repeated hour and wrong if the rules change.

## Consequences

- Same results everywhere; tests use fixed instants and dates and need no `TZ` setup.
- `oh3-core` exposes `jiff::Timestamp` and `jiff::civil::Date` in its API, so storage and the app depend on `jiff`
  too.
- A tzdb change for Germany needs a jiff update and a release; the bundled data is frozen at the jiff version.
- Studios outside Berlin, or users in another zone, would need a zone setting: not planned.
