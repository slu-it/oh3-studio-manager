# 0011. Ids: UUIDv7 made by the app, stored as 16-byte BLOBs

- **Status:** Accepted; amended by [0013](0013-calendar-time-and-bookings.md)
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`).
- **Date:** 2026-12-13

## Context

Today the data lives in one SQLite file on one Mac (ADR 0003). Later it may move to an external database, or several
clients may sync or merge their data. Ids the database hands out (an `INTEGER PRIMARY KEY` with `AUTOINCREMENT`)
collide as soon as two clients create rows independently, and a client that is offline cannot get one at all. So
ids must be globally unique and made where the row is made. Nothing has been released yet (no tag), so the studios
table can still change in place.

Measured / read:
- `uuid` 1.29.3 (already in the lock file through accesskit): `Uuid::now_v7()` is documented as "All UUIDs generated
  through this method by the same process are guaranteed to be ordered by their creation"; a shared counter orders
  ids made within the same millisecond (source `uuid-1.29.3/src/v7.rs`; test `ids_made_later_compare_greater`, 1000
  ids in a row).
- `rusqlite` 0.44's `uuid` feature binds a `Uuid` as a BLOB of its 16 bytes in RFC byte order (`as_bytes()`), and
  reads one only from a 16-byte BLOB: another length is `FromSqlError::InvalidBlobSize`, another type `InvalidType`
  (source `rusqlite-0.44.0/src/types/{to_sql,from_sql}.rs`; tests `ids_are_stored_as_16_byte_blobs`,
  `an_unreadable_stored_id_is_an_error`).
- `Uuid` derives `Ord` on its 16 bytes (`struct Uuid([u8; 16])`, `uuid-1.29.3/src/lib.rs`), so it orders by byte
  order by construction, the same as SQLite compares BLOBs (`memcmp`): `ORDER BY id` in SQL and sorting `StudioId`s
  in Rust agree.

## Decision

- Every entity id is a UUID version 7 (time-ordered), made by the app, never by the database. For studios:
  `oh3_core::StudioId(pub Uuid)` (`Copy`, `Eq`, `Hash`, `Ord`); `StudioId::new()` calls `Uuid::now_v7()`.
  `Database::add_studio` makes the id on the storage worker (ADR 0008) and inserts it.
- Stored as a 16-byte BLOB (rusqlite's `uuid` feature): `id BLOB PRIMARY KEY NOT NULL CHECK (typeof(id) = 'blob'
  AND length(id) = 16)`. The `typeof` term is needed because `length()` counts the characters of a TEXT and the
  digits of an INTEGER, so a 16-character text or a 16-digit number would pass a length check alone.
- Tables keyed by such an id are `WITHOUT ROWID`: the id is the primary key and the rows are small, the case SQLite
  recommends it for (no second b-tree from rowid to id). Nothing in the storage code uses a rowid
  (`last_insert_rowid` is gone; `DELETE … RETURNING` works on such tables).
- The same applies to every future entity table: its id type is a newtype over `Uuid` in `oh3-core`.
- Migration 1 was amended in place for this (no release had shipped).

Alternatives:
- `INTEGER PRIMARY KEY AUTOINCREMENT` (the previous state): smallest and readable, but ids collide between clients
  and need the database to make them.
- UUIDv4: unique, but random; inserts land anywhere in the primary-key b-tree and the id says nothing about order.
- TEXT with the 36-character form: readable in the `sqlite3` CLI, but more than twice the size per id and per index
  entry.
- ULID: the same idea as UUIDv7 (time plus randomness), but no standard UUID type in other databases and one more
  crate; UUIDv7 maps 1:1 to a native `uuid` column.

## Consequences

- In the `sqlite3` CLI ids show as BLOBs; read them with `hex(id)`.
- Ids are hard to guess but not secret: they are no access control.
- A v7 id contains its creation time (millisecond); anyone holding the id knows when the row was made.
- Ordering by id is roughly the creation order: exact within one process, across clients only as exact as their
  clocks, and a clock that goes back on one client weakens it further. The user's order stays the `position` column.
- `StudioId::new()` reads the system clock and the OS random source; since ADR 0013 so do `EntryId::new()` and
  `EntryTypeId::new()`. These are the only such access in `oh3-core`.
  Tests that need fixed ids build them from small numbers (`Uuid::from_u128(n)`), so cases stay readable.
- A data file made before this decision (schema 1 with integer ids; local dev runs only, nothing was released) is not
  migrated: the studio list fails to load and Add fails. Delete it.
- What UUIDs do not solve yet for syncing (deletes, shared order, change tracking, conflicts):
  [sync readiness idea](../ideas/sync-readiness.md).
