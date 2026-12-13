# 0012. Studio colours: eight fixed, named colours stored by key

- **Status:** Accepted
- **Date:** 2026-12-13

## Context

Studios need a colour to tell them apart in lists and, later, in a calendar (idea "more details per studio"). The
colour has to survive light and dark theme, and the file may be read by a newer or older app.

Measured:
- SQLite accepts `ALTER TABLE studios ADD COLUMN color TEXT NOT NULL DEFAULT 'blue' CHECK (...)` on the `WITHOUT
  ROWID` table, and the rows that exist get `'blue'`
  (test `studios_of_a_version_1_database_turn_blue_when_it_is_migrated`: a version 1 file with two studios is opened
  and both read back blue, names and order kept, `user_version` at the current version).
- The CHECK refuses `'grey'`, `'Blue'` and `''` (test `the_table_refuses_colours_that_are_no_key`).

Read: SQLite cannot alter a CHECK constraint on an existing column; changing it needs a rebuilt table.

## Decision

- A fixed palette of eight named colours: red, orange, yellow, green, teal, blue, purple, pink (in that order,
  `StudioColor::ALL`). Every studio has exactly one; the default is blue.
- The database stores the colour's lowercase English key as TEXT: `color TEXT NOT NULL DEFAULT 'blue' CHECK (color
  IN ('red', ..., 'pink'))` (migration 2). The key of a released colour never changes. The DEFAULT exists because
  `ADD COLUMN ... NOT NULL` needs one; it gives existing studios blue. `add_studio` still writes the key explicitly.
- `oh3-core` has `StudioColor` with `key()` and `from_key()` (case-sensitive) and no RGB values. The RGB values live in
  the app (`crates/oh3-app/src/studio_colors.rs`), one light and one dark value per colour, never in the database or
  `oh3-core`.
- Reading maps the key back; an unknown key is `StorageError::InvalidStudioColor { id, key }`, not a silent fallback.
- Adding a colour later takes all of these:
  - `oh3-core`: the enum variant, its arm in `key()`, and its place in `StudioColor::ALL`. Nothing forces the last
    one, but `from_key` and the picker read `ALL`, so a colour missing there can neither be read back nor picked.
  - `oh3-app`: its light and dark value in `studio_colors::fill` and its arm in `studio_colors::name`, and its names
    (de and en) in the `[color]` table of `locales/app.toml`.
  - The check mark: decide whether the new fill is light (relative luminance above 0.5, near-black mark) and update
    `the_mark_is_dark_on_yellow_and_white_on_the_other_colours`, which names yellow as the only light fill.
  - `oh3-storage`: a table-rebuild migration with the longer CHECK (create a new table, copy, drop the old one,
    rename). The schema version rises, so an older app refuses the newer file (ADR 0003's newer-schema rule) instead
    of failing on a key it does not know.
  - The docs: the table of values below, the palette in `features/studios.md`, the keys in `features/data-storage.md`.
  - The layout: nine swatches need 9 x 44 + 8 x 12 = 492 pt, more than the sheet's 440-pt content, so the row would
    wrap in the wide sheet too and the `case::wide` case of `the_swatches_fit_in_the_sheet_and_wrap_when_it_is_narrow`
    changes. Decide the layout (smaller spacing, a wider sheet, or two rows) then.
- Changing name and colour is one command: `StoreCommand::Update(id, name, color)` and `Database::update_studio`,
  one `UPDATE` of both columns; it replaces `Rename` / `rename_studio`.

## Consequences

- Migration from version 1 needs no data work: existing studios become blue.
- The rebuild migration for a future colour is safe today: no table references `studios` with `ON DELETE CASCADE`
  (ADR 0003 forbids dropping such a parent in a migration). The first table that references studios must revisit this.
- The palette cannot be extended without a release that bumps the schema version; older apps then refuse the file.
- The colours show as a swatch picker in the add/edit sheet and as dots before the studio's name in the sidebar, the
  Studios page and the detail page's header (`features/studios.md`). The RGB values live in
  `crates/oh3-app/src/studio_colors.rs`, one light and one dark value each; red equals `style::destructive` (a test
  pins them equal):

  | key | de / en | light | dark |
  |---|---|---|---|
  | red | Rot / Red | #FF3B30 | #FF453A |
  | orange | Orange / Orange | #FF9500 | #FF9F0A |
  | yellow | Gelb / Yellow | #FFCC00 | #FFD60A |
  | green | Grün / Green | #34C759 | #30D158 |
  | teal | Türkis / Teal | #30B0C7 | #40C8E0 |
  | blue | Blau / Blue | #007AFF | #0A84FF |
  | purple | Lila / Purple | #AF52DE | #BF5AF2 |
  | pink | Pink / Pink | #E5399E | #F25AB4 |
