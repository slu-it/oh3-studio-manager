# 0012. Studio colours: eight fixed, named colours stored by key

- **Status:** Accepted; amended by [0021](0021-apca-marks.md)
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`).
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 2 is folded into one baseline
  migration; the schema version restarted at 1.
- **Date:** 2026-12-13

## Context

Studios need a colour to tell them apart in lists and, later, in a calendar (idea "more details per studio"). The
colour has to survive light and dark theme, and the file may be read by a newer or older app.

Measured:
- SQLite accepts `ALTER TABLE studios ADD COLUMN color TEXT NOT NULL DEFAULT 'blue' CHECK (...)` on the `WITHOUT
  ROWID` table, and the rows that exist get `'blue'`
  (test `studios_of_a_version_1_database_turn_blue_when_it_is_migrated`, removed by ADR 0019 with the upgrade path: a
  version 1 file with two studios is opened and both read back blue, names and order kept, `user_version` at the
  current version).
- The CHECK refuses `'grey'`, `'Blue'` and `''` (test `the_table_refuses_colours_that_are_no_key`).

Read: SQLite cannot alter a CHECK constraint on an existing column; changing it needs a rebuilt table.

## Decision

- A fixed palette of eight named colours: red, orange, yellow, green, teal, blue, purple, pink (in that order,
  `StudioColor::ALL`). Every studio has exactly one; the default is blue.
- The database stores the colour's lowercase English key as TEXT: `color TEXT NOT NULL DEFAULT 'blue' CHECK (color
  IN ('red', ..., 'pink'))` (migration 2). The key of a released colour never changes. The DEFAULT exists because
  `ADD COLUMN ... NOT NULL` needs one; it gives existing studios blue. `add_studio` still writes the key explicitly.
- `oh3-core` has `StudioColor` with `key()` and `from_key()` (case-sensitive) and no RGB values. The RGB values live in
  the app (`crates/oh3-ui/src/studio_colors.rs`), one light and one dark value per colour, never in the database or
  `oh3-core`.
- Reading maps the key back; an unknown key is `StorageError::InvalidStudioColor { id, key }`, not a silent fallback.
- Adding a colour later takes all of these:
  - `oh3-core`: the enum variant, its arm in `key()`, and its place in `StudioColor::ALL`. Nothing forces the last
    one, but `from_key` and the picker read `ALL`, so a colour missing there can neither be read back nor picked.
  - `oh3-ui` (before ADR 0022 `oh3-app`): its light and dark value in `studio_colors::fill` and its arm in
    `studio_colors::name`, and its names (de and en) in the `[color]` table of `locales/app.toml`.
  - The mark (the swatch's check, a calendar block's text): nothing to decide; `contrast_mark` picks black or white
    by APCA contrast (ADR 0021), and `the_mark_on_every_fill_reaches_the_contrast_for_small_text` checks the new fill
    reaches |Lc| 50. A fill on which neither does needs another value.
  - `oh3-storage`: a table-rebuild migration with the longer CHECK, following the rebuild rule in the `MIGRATIONS`
    doc comment (bookings reference `studios` since migration 3): `PRAGMA defer_foreign_keys = ON;` as the first
    statement; `CREATE TABLE studios_copy AS SELECT … FROM studios;`; `DROP TABLE studios;`; `CREATE TABLE studios
    (…)` again under its own name with the longer CHECK; `INSERT INTO studios … SELECT … FROM studios_copy;`; `DROP
    TABLE studios_copy;`. Not "create `studios_new`, copy, drop, rename": the rename does not satisfy the deferred
    check, and the commit fails (measured with SQLite 3.55.0, test
    `renaming_a_new_table_onto_a_referenced_name_fails_even_with_deferred_foreign_keys`). The schema version rises,
    so an older app refuses the newer file (ADR 0003's newer-schema rule) instead of failing on a key it does not
    know.
  - The docs: the table of values below, the palette in `features/studios.md`, the keys in `features/data-storage.md`.
  - The layout: nine swatches need 9 x 44 + 8 x 12 = 492 pt, more than the sheet's 440-pt content, so the row would
    wrap in the wide sheet too and the `case::wide` case of `the_swatches_fit_in_the_sheet_and_wrap_when_it_is_narrow`
    changes. Decide the layout (smaller spacing, a wider sheet, or two rows) then.
- Changing name and colour is one command: `StoreCommand::Update(id, name, color)` and `Database::update_studio`,
  one `UPDATE` of both columns; it replaces `Rename` / `rename_studio`.

## Consequences

- Migration from version 1 needs no data work: existing studios become blue.
- The rebuild migration for a future colour keeps the bookings: `bookings.studio_id` references `studios` without an
  `ON DELETE` action (a `CASCADE` would delete every booking when the drop deletes the studios' rows; ADR 0003's
  rule keeps references free of actions), and the rebuild defers the foreign keys and recreates `studios` under its
  own name, so the rows inserted back satisfy the references by the commit. A rebuild that loses a studio a booking
  uses fails at the commit and the whole run rolls back. Tests
  (`crates/oh3-storage/src/entries/rebuild_tests.rs`):
  `rebuilding_a_referenced_table_with_deferred_foreign_keys_keeps_the_entries`,
  `rebuilding_a_referenced_table_without_deferred_foreign_keys_fails_and_keeps_everything`,
  `a_deferred_rebuild_that_loses_a_referenced_row_fails_and_keeps_everything`.
- The palette cannot be extended without a release that bumps the schema version; older apps then refuse the file.
- The colours show as a swatch picker in the add/edit sheet and as dots before the studio's name in the sidebar, the
  Studios page and the detail page's header (`features/studios.md`). The RGB values live in
  `crates/oh3-ui/src/studio_colors.rs`, one light and one dark value each; red equals `style::destructive` (a test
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
- Marks on a fill (the swatch's check, a calendar block's text since ADR 0013) are black or white, whichever has the
  higher WCAG contrast ratio with the fill (`studio_colors::contrast_mark`). On this palette that is black everywhere,
  from 5.1:1 (light purple) to 14.9:1 (dark yellow). Amended 2026-12-13: the first rule drew white on every fill but
  yellow (white up to relative luminance 0.5, near-black #1C1C1E above), which left block text in the calendar at
  2.0–4.1:1, under WCAG AA's 4.5:1 for small text, on every colour but yellow; near-black still missed it on light blue,
  purple and pink. The pattern of a type (ADR 0015) moves 40 % (20 % since 2026-12-17) away from the mark (toward white under
  black text), so text crossing it contrasts at least as much as on the fill; moved toward the mark, as first built,
  black text on stripes fell to 3.2:1.
  Amended 2026-12-17: on a booking's page the entries that are not its own are mixed with the panel at 25 %, and their
  text is that black or white moved toward the fill as far as it keeps 3:1 on the fill and the pattern
  (`block::greyed_mark`), so they recede behind the booking's own; see `docs/features/calendar.md`.
  Amended 2026-12-18 by [0021](0021-apca-marks.md): `contrast_mark` picks by APCA lightness contrast, not the WCAG 2
  ratio: white on red, blue, purple, pink and the light teal, black on orange, yellow, green and the dark teal, at
  least |Lc| 55. The "black everywhere" and the 4.5:1 above are the rule before that.
