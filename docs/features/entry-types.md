# Entry types

An entry type labels entries ("Shooting", "Umbau"): an id, a name and the pattern its entries are drawn with (plain
or one of four, ADR 0015). The user manages them on the second tab of the Configuration page, in the order they
arranged by dragging. Storage, the seed types and the worker's commands are in `data-storage.md` and ADR 0008. A
type can be flagged as keeping a team member busy (`needs_person`); its entries then count for the staffing
conflicts (ADR 0018).

## Behaviour
- **Tab:** Configuration > "Terminarten"/"Entry types" (sidebar sub row, or the second segment of the tab control;
  `configuration.md`). The list is the Studios page's (inset-grouped card, 48-pt rows, separators, hover and focus look,
  add row last: `studios.md`, shared code `widgets/ordered_list.rs`), with these differences: instead of the dot a
  grey swatch 28 × 18 pt with the type's pattern (flat for plain), the labels and the add row's text starting after it;
  a row's name is plain text, no button (there is no page of a type), and nothing is painted after it: the swatch shows
  the pattern, its name is only for screen readers ("Shooting, Punkte"/"Shooting, Dots" for a patterned type, "Shooting"
  for a plain one; `Row::accessible_suffix`); then pencil ("X bearbeiten"/"Edit X"), trash ("X
  löschen"/"Delete X") and the drag grip ("X verschieben"/"Move X"). The add row is "Terminart hinzufügen"/"Add entry
  type"; without types the weak hint "Noch keine Terminarten"/"No entry types yet" shows above the card. The rows are
  the last confirmed list of the worker (`app.entry_types`), or a dropped new order until the worker confirms it.
- **Reorder:** dragging a grip works as on the Studios page; the drop shows the new order at once and sends
  `ReorderTypes` with all ids.
- **Name rule:** 1 to 50 characters after trimming (`MAX_TYPE_NAME_CHARS`); no other type may have the same name
  ignoring case, Unicode-aware ("ÄRGER" is "Ärger", `TypeName::same_as`). A type may change its own name to another
  case.
- **The sheet:** the studio sheet's modal (centred, dimmed backdrop, buttons row), titled "Neue Terminart"/"New entry
  type" or "Terminart bearbeiten"/"Edit entry type", with the label "Name" and a text field (focused on open), the
  label "Muster"/"Pattern" over the five pattern swatches (Plain selected for a new type, the type's pattern when
  editing; `widgets/pattern_swatches.rs`), a line "Auch bei: Mietstudio, Event"/"Also used by: Mietstudio, Event"
  naming the other types with the chosen pattern (none for plain or when no other has it; the full text, so it may
  wrap to two lines; its height is reserved for the tallest note any pattern would show, so the buttons never move) and
  Cancel/Save. The choice is stored only by Save.
  While the name cannot be saved a hint shows below the field and Save is disabled: "Bitte einen Namen eingeben"/"Please
  enter a name" (empty), "Der Name darf höchstens 50 Zeichen lang sein"/"The name may have at most 50 characters" (too
  long) or "Diese Terminart gibt es schon"/"This entry type already exists" (another type has the name). Save sends
  `AddType(fields)` or `UpdateType(id, fields)` (`TypeFields`: name, pattern, `needs_person`); an edit that changes
  neither name nor pattern closes without a command. The sheet has no control for the flag yet: a new type is
  unflagged, an edit sends the type's own flag unchanged, so it never clears it.
  A duplicate name that slips past this check (another instance) comes back as a failed save in the error banner.
- **Delete confirmation:** a modal "Terminart löschen?"/"Delete entry type?" with "„X“ wird endgültig
  gelöscht."/"\"X\" will be deleted permanently." and a second line from the count of entries of that type, which
  opening the dialog asks the worker for (`CountEntries(Type(id))`, once): "Kein Termin nutzt diese Terminart."/"No
  entry uses this entry type." (0), "1 Termin verliert seine Terminart."/"1 entry will lose its entry type.", "n
  Termine verlieren ihre Terminart."/"n entries will lose their entry type.". The line appears when the count
  arrives; a count of another target is ignored, and a count from before the opening never shows (the app forgets the
  last count when a dialog opens). The line's height is reserved from the start, so the buttons do not move. Buttons:
  Cancel (emphasised, default) and Delete (destructive), which sends `DeleteType(id)` (`docs/safety.md`); Escape
  cancels, Enter does nothing, a click outside does nothing.

## Key bindings
In the sheet Enter saves when the name is valid and the field (or nothing) had the focus at the start of the frame (the
frame the sheet opens in ignores Enter; the rule is `dialogs/enter.rs::enter_saves`, shared with the studio and entry
sheets); with a pattern swatch focused Enter picks it and does not save (Space picks too). The five swatches are Tab
stops, in order, between the name field and Cancel. Escape cancels; a click outside does nothing. In the delete dialog
Escape cancels and Enter does nothing. Row buttons are Tab stops, the grip is not.

## Code
`crates/oh3-app/src/pages/entry_types.rs` (the tab; tests in `pages/entry_types/tests.rs`),
`widgets/ordered_list.rs` (shared list; `Leading` is the dot or the swatch), `widgets/pattern_swatches.rs`
(the picker), `type_patterns.rs` (`swatch`, the grey, names), `dialogs/type_sheet.rs` (sheet, `save_outcome`,
`shared_with`; separate from `dialogs/sheet.rs` because its fields and checks differ; both use `dialogs/name_field.rs`
for the name field, the Enter rules and the hint line),
`dialogs/confirm.rs` (`Target::{Studio, Type, Entry, Booking, Customer}`),
`dialogs/mod.rs` (`Dialogs`: `open_new_type`, `open_edit_type`, `ask_delete_type`; the question of
an opened delete dialog, the count, which it sends first in `show`), `pages/configuration.rs` (tabs),
`pages/mod.rs` (`PageContext::reordered_types`), `app.rs`
(`reorder_types`, forgetting the count), `oh3_core::ConfigTab::EntryTypes`; strings `type.*` and
`nav.entry_types` in `locales/app.toml`.
