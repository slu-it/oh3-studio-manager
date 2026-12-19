# 0015. Entry type patterns: five tone-on-tone patterns stored by key

- **Status:** Accepted
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 5 is folded into one baseline
  migration; the schema version restarted at 1.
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
  (`crates/oh3-storage/src/migrations/version_5_tests.rs`, removed by ADR 0019 with the upgrade path): a version 4
  file with a striped and a plain type of the user's and entries of a seed, of both and one untyped is opened; ids,
  names, positions and every entry with its `type_id` are kept, the striped type reads `stripes` and every other
  `plain`, the columns are `id, name, position, pattern`, `PRAGMA foreign_key_check` is empty and `user_version` is 5.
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
  (ADR 0008). Since ADR 0018 the flag `needs_person` goes with them: both take one `TypeFields { name, pattern,
  needs_person }` (`AddType(fields)`, `UpdateType(id, fields)`), so no argument can be swapped. (Since ADR 0023 the
  flag is the planning role: `TypeFields { name, pattern, staffing }`.)
- Adding a pattern later takes: the enum variant, its arm in `key()` and its place in `TypePattern::ALL` (`from_key`
  reads `ALL`); its drawing and its names (de and en) in the app; and a table-rebuild migration of `entry_types` with
  the longer CHECK, following the rebuild rule in the `MIGRATIONS` doc comment (`calendar_entries.type_id` references
  `entry_types`; ADR 0012 lists the steps). The schema version rises with it.

## Drawing

`crates/oh3-ui/src/type_patterns.rs` is the one place that draws a pattern (`paint`), colours it (`color`) and names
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
- Colour: the fill moved 20 % away from the text mark (toward white under black text, toward black under white), for
  every pattern. Amended 2026-12-17: first 40 %, as in the mockup; in the real app the stronger pattern made the text
  harder to read. A requested or cancelled booking's look takes the colour from its paler fill and text; a look behind
  a booking's own entries mixes it with the panel as it mixes the fill; the greyed text keeps 3:1 on the fill and on
  the pattern colour. A plain look carries no pattern colour.
- Month chips and half-hour-high blocks draw the same pattern at the same size and are cut by the same clip, however
  little of it fits: accepted as it comes.
- Accessible names are unchanged: the pattern is not part of a block's name.

## Picker and list

- **Swatch:** a rounded rectangle 36 × 24 pt, corner `BLOCK_CORNER` (4), centred in a 44 × 44 hit area, filled with
  the neutral grey #8E8E93 (iOS system grey; the same in both themes, `type_patterns::GREY_LIGHT`/`GREY_DARK`) with the
  pattern on it in `type_patterns::color(grey, contrast_mark(grey))`. `type_patterns::swatch` paints grey and pattern,
  for the picker and the list alike. A patterned colour on every type would clash with the studio colours of the
  blocks; grey says "this is about the pattern only". In a swatch a line pattern has one line through the swatch's
  centre, not through the clip's starting corner as on a block: a grid started at the corner left only two corner
  fragments of the wide stripes in the 28 × 18 list swatch (seen in the real app), and the centred band reads as wide
  stripes in both sizes. Dots keep the block's grid.
- **Picker** (`widgets/pattern_swatches.rs`, built like the studio sheet's colour swatches): five swatches in
  `TypePattern::ALL` order, wrapping when narrow. Selected: a 2-pt ring in the text colour 2 pt outside the rectangle
  (corner grown by the gap) and the Phosphor check in `contrast_mark(grey)`; hover and focus take the icon buttons'
  highlight. Each is a radio button named `type_patterns::name(pattern)` with its selected state and a Tab stop; Space
  and Enter pick it, and Enter on a swatch does not save (`enter_saves`). The sheet stores the choice only with Save.
- **Shared note:** under the picker one weak small line, "Auch bei: Mietstudio, Event"/"Also used by: Mietstudio,
  Event": the other confirmed types with the selected pattern in list order (`type_sheet::shared_with`), nothing for
  plain, the edited type left out. The full text is shown, so it may wrap to two lines in the 440-pt sheet. The line's
  height is reserved as the tallest of the notes the four non-plain patterns would show, laid out at the sheet's width
  (`name_field::reserved_line`, which `hint_line` shares), so the buttons do not move when the selection changes. The
  note informs; it does not block.
- **List legend:** every row of the entry types list has a swatch 28 × 18 pt, corner 3, in the leading slot where the
  Studios page has its dot (flat for plain, dimmed while its row is dragged like the dot). The slot is as wide as the
  widest leading item of the list, so labels and the add row's text start on one x; the Studios page's x is unchanged
  (`ordered_list::Leading::{Dot, Pattern}`). The row shows the swatch and the type's name, nothing more: the
  pattern's name is only for screen readers (`Row::accessible_suffix`, not painted), so a row's accessible name is
  "Shooting, Punkte" for a patterned type and "Shooting" for a plain one.

## Consequences

- The set of patterns cannot be extended without a release that bumps the schema version; older apps then refuse the
  file.
