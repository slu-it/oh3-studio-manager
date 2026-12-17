# 0015. Entry type patterns: five tone-on-tone patterns stored by key

- **Status:** Accepted
- **Date:** 2026-12-17

## Context

A calendar block's hue is its studio's colour (ADR 0012) and its paleness its booking's status (ADR 0014). The type of
an entry should be recognisable on the block as well, without a third colour: until now a type could only be
"striped" or not (`entry_types.striped`, 0 or 1), which tells two kinds of type apart at most.

Measured (SQLite 3.55.0, the bundled one):
- `ALTER TABLE entry_types ADD COLUMN pattern TEXT NOT NULL DEFAULT 'plain' CHECK (...)` on the `WITHOUT ROWID` table
  gives every existing row `'plain'`; `UPDATE … SET pattern = 'stripes' WHERE striped = 1` then maps the striped ones.
- `ALTER TABLE entry_types DROP COLUMN striped` is accepted although the column has a CHECK of its own (`striped IN
  (0, 1)`). Nothing is rebuilt, so the references of `calendar_entries.type_id` are untouched. Test
  `a_version_4_file_keeps_its_types_and_entries_and_its_striped_type_gets_stripes`
  (`crates/oh3-storage/src/migrations/version_5_tests.rs`): a version 4 file with a striped and a plain type of the
  user's and entries of a seed, of both and one untyped is opened; ids, names, positions and every entry with its
  `type_id` are kept, the striped type reads `stripes` and every other `plain`, the columns are `id, name, position,
  pattern`, `PRAGMA foreign_key_check` is empty and `user_version` is 5.
- The CHECK refuses `'Dots'`, `'grey'` and `''` (test `the_table_refuses_patterns_that_are_no_key`).

Read: SQLite cannot alter a CHECK constraint on an existing column; changing it needs a rebuilt table (as for the
studio colours, ADR 0012). SQLite's `ALTER TABLE` documentation: `DROP COLUMN` fails when the column is a key, is
indexed, is named by a view, a trigger, a foreign key, a generated column or a CHECK of another column or of the table;
a CHECK of the column itself does not stop it.

## Decision

- Five fixed patterns, in this order (`TypePattern::ALL`); every type has exactly one, the default is plain:

  | key | de / en |
  |---|---|
  | plain | Ohne / None |
  | stripes | Streifen / Stripes |
  | reverse_stripes | Gegenstreifen / Reverse stripes |
  | dots | Punkte / Dots |
  | wide_stripes | Breite Streifen / Wide stripes |

- The database stores the pattern's lowercase English key as TEXT, like the studio colours (ADR 0012): `pattern TEXT
  NOT NULL DEFAULT 'plain' CHECK (pattern IN ('plain', 'stripes', 'reverse_stripes', 'dots', 'wide_stripes'))`. The
  key of a released pattern never changes. The DEFAULT exists because `ADD COLUMN ... NOT NULL` needs one;
  `add_entry_type` writes the key explicitly.
- Migration 5 adds the column, gives the types that were striped `stripes` (every other one, the five seeds included,
  stays `plain`) and drops `striped`. The schema version rises to 5, so an older app refuses the file (ADR 0003's
  newer-schema rule).
- `oh3-core` has `TypePattern` with `key()` and `from_key()` (case-sensitive, reads `ALL`), and `EntryType { id, name,
  pattern }`. No colours and no geometry there: the app draws the patterns.
- Reading maps the key back; an unknown key is `StorageError::InvalidTypePattern { id, key }`, not a silent fallback.
- Name and pattern are written together: `StoreCommand::AddType(name, pattern)` / `UpdateType(id, name, pattern)`,
  `Database::add_entry_type(name, pattern)` / `update_entry_type(id, name, pattern)`, on the storage worker thread
  (ADR 0008).
- Adding a pattern later takes: the enum variant, its arm in `key()` and its place in `TypePattern::ALL` (`from_key`
  reads `ALL`); its drawing and its names (de and en) in the app; and a table-rebuild migration of `entry_types` with
  the longer CHECK, following the rebuild rule in the `MIGRATIONS` doc comment (`calendar_entries.type_id` references
  `entry_types`; ADR 0012 lists the steps). The schema version rises with it.

## Drawing

`crates/oh3-app/src/type_patterns.rs` is the one place that draws a pattern (`paint`), colours it (`color`) and names
it (`name`, from the `[pattern]` table of `locales/app.toml`); the calendar's blocks, month chips, drag preview and the
"behind" looks of a booking's page go through `Look::paint`, which calls it. Nothing in it assumes a calendar block.

| pattern | shape | spacing | size |
|---|---|---|---|
| plain | none | – | – |
| stripes | lines rising to the right at 45° | 8 pt, measured across them | 3 pt wide |
| reverse_stripes | the same, falling to the right | 8 pt | 3 pt wide |
| dots | circles on a hex grid, first at its top left | 8 pt; rows 6.93 apart, odd rows 4 right | radius 1.75 pt |
| wide_stripes | lines rising like stripes | 16 pt | 7 pt wide |

- Clip: the block shrunk by r·(1−1/√2) of its corner radius, plus half the line's width (lines) or the dot's radius
  (dots), so nothing leaves the rounded corners. The lines cover the clip and are cut by it; the dots' centres lie
  within the clip (rows and columns go on while the centre is), and a dot is cut only by the block's corner clip (the
  block shrunk by r·(1−1/√2)), so none is cut in half at the near edges.
  Only the part inside the painter's clip rect is worked out (`dots_within`), so a block scrolled mostly out of view
  costs little; the grid stays anchored at the clip's top left, whatever part is visible.
- Colour: the fill moved 40 % away from the text mark (toward white under black text, toward black under white), for
  every pattern. A requested or cancelled booking's look takes the colour from its paler fill and text; a look behind
  a booking's own entries mixes it with the panel as it mixes the fill; the greyed text keeps 3:1 on the fill and on
  the pattern colour. A plain look carries no pattern colour.
- Month chips and half-hour-high blocks draw the same pattern at the same size and are cut by the same clip, however
  little of it fits: accepted as it comes.
- Accessible names are unchanged: the pattern is not part of a block's name.

## Picker and list

(P3) — to follow.

## Consequences

- Until the patterns are picked, every pattern but plain is labelled "gestreift" in the entry types tab and shown as
  the ticked "Gestreift darstellen" box in the type sheet; ticking the box gives `stripes`, unticking `plain`, and an
  edit that leaves the box alone keeps the type's pattern.
- The set of patterns cannot be extended without a release that bumps the schema version; older apps then refuse the
  file.
