# Entry types

An entry type labels entries ("Shooting", "Umbau"): an id, a name and the pattern its entries are drawn with (plain
or one of four, ADR 0015). The user manages them on the second tab of the Configuration page, in the order they
arranged by dragging. Storage, the seed types and the worker's commands are in `data-storage.md` and ADR 0008. A
type has a planning role (`staffing`, ADR 0023): its entries keep a team member busy (Binds, they count for the
staffing conflicts, ADR 0018), need somebody free while they run (NeedsFree, the default) or only block time (Marker,
the seed "Blockiert"). Until the type sheet offers the three roles, its checkbox "needs a team member" maps to the
role: ticked for Binds; ticking sets Binds, unticking NeedsFree; a Marker type saved without touching the box stays a
marker.

## Behaviour
- **Tab:** Configuration > "Eintragsarten"/"Entry types" (sidebar sub row, or the second segment of the tab control;
  `configuration.md`). The list is the Studios page's (inset-grouped card, 48-pt rows, separators, hover and focus look,
  add row last: `studios.md`, shared code `widgets/ordered_list.rs`), with these differences: instead of the dot a
  grey swatch 28 × 18 pt with the type's pattern (flat for plain), the labels and the add row's text starting after it;
  a row's name is plain text, no button (there is no page of a type). The pattern's name is not painted: the swatch shows
  it, and its name is only for screen readers ("Shooting, Punkte"/"Shooting, Dots" for a patterned type, "Shooting"
  for a plain one; `Row::accessible_suffix`). The only thing painted after the name is the icon of a type that binds a
  team member (role Binds; not for NeedsFree or Marker): a Phosphor `USER` icon
  (Regular) in the label's colour, painted only, with no node of its own (`Row::trailing_icon`; the label is cut to leave it
  room); its row's name then ends with ", bindet eine Person"/", needs a team member" after the pattern
  ("Shooting, Punkte, bindet eine Person"; "Shooting, bindet eine Person" for a plain one). Then pencil ("X bearbeiten"/"Edit X"), trash ("X
  löschen"/"Delete X") and the drag grip ("X verschieben"/"Move X"). The add row is "Eintragsart hinzufügen"/"Add entry
  type"; without types the weak hint "Noch keine Eintragsarten"/"No entry types yet" shows above the card. The rows are
  the last confirmed list of the worker (`app.entry_types`), or a dropped new order until the worker confirms it.
- **Reorder:** dragging a grip works as on the Studios page; the drop shows the new order at once and sends
  `ReorderTypes` with all ids.
- **Name rule:** 1 to 50 characters after trimming (`MAX_TYPE_NAME_CHARS`); no other type may have the same name
  ignoring case, Unicode-aware ("ÄRGER" is "Ärger", `TypeName::same_as`). A type may change its own name to another
  case.
- **The sheet:** the studio sheet's modal (centred, dimmed backdrop, buttons row), titled "Neue Eintragsart"/"New entry
  type" or "Eintragsart bearbeiten"/"Edit entry type", with the label "Name" and a text field (focused on open), the
  label "Muster"/"Pattern" over the five pattern swatches (Plain selected for a new type, the type's pattern when
  editing; `widgets/pattern_swatches.rs`), a line "Auch bei: Mietstudio, Event"/"Also used by: Mietstudio, Event"
  naming the other types with the chosen pattern (none for plain or when no other has it; the full text, so it may
  wrap to two lines; its height is reserved for the tallest note any pattern would show, so the buttons never move), the
  checkbox "Bindet eine Person aus dem Team"/"Needs a team member" with the info icon right of its text (below) and
  Cancel/Save. The choices are stored only by Save. The checkbox is unticked for a new type (NeedsFree) and ticked when
  editing a type that binds; ticking sets Binds, unticking NeedsFree, and a role the box was not touched for is saved
  as it was (a Marker stays a Marker); it and the icon are each at least 44 pt tall, and ticking it moves nothing (the row is always there). The
  icon (`oh3-sheets/src/info_icon.rs`, as on the entry sheet's title) is named "Hinweis zur Person aus dem Team"/"About
  the team member" and shows, on hover and as a popup on a click, a tap or Space/Enter: "Kalendereinträge dieser Art
  brauchen die ganze Zeit eine Person aus dem Team und danach eine Pause. Kalender und Eintragsdialog warnen, wenn
  dafür nicht genug Personen im Dienst sind (Einstellungen › Planung)."/"Calendar entries of this type need a team
  member the whole time, then a break. The calendar and the entry sheet warn when there are not enough people
  working for that (Configuration › Planning)." (ADR 0018). While the name cannot be saved a hint shows below the field
  and Save is disabled: "Bitte einen Namen eingeben"/"Please enter a name" (empty), "Der Name darf höchstens 50 Zeichen
  lang sein"/"The name may have at most 50 characters" (too long) or "Diese Eintragsart gibt es schon"/"This entry type
  already exists" (another type has the name). Save sends `AddType(fields)` or `UpdateType(id, fields)` (`TypeFields`:
  name, pattern, `staffing`); an edit that changes neither name, pattern nor role closes without a command; one that
  changes only the role sends `UpdateType`. A duplicate name that slips past this check (another instance) comes back as
  a failed save in the error banner.
- **Delete confirmation:** a modal "Eintragsart löschen?"/"Delete entry type?" with "„X“ wird endgültig
  gelöscht."/"\"X\" will be deleted permanently." and a second line from the count of entries of that type, which
  opening the dialog asks the worker for (`CountEntries(Type(id))`, once): "Kein Kalendereintrag nutzt diese Eintragsart."/"No
  calendar entry uses this entry type." (0), "1 Kalendereintrag verliert seine Eintragsart."/"1 calendar entry will lose its entry type.", "n
  Kalendereinträge verlieren ihre Eintragsart."/"n calendar entries will lose their entry type.". The line appears when the count
  arrives; a count of another target is ignored, and a count from before the opening never shows (the app forgets the
  last count when a dialog opens). The line's height is reserved from the start, so the buttons do not move. Buttons:
  Cancel (emphasised, default) and Delete (destructive), which sends `DeleteType(id)` (`docs/safety.md`); Escape
  cancels, Enter does nothing, a click outside does nothing.

## Key bindings
In the sheet Enter saves when the name is valid and the field (or nothing) had the focus at the start of the frame (the
frame the sheet opens in ignores Enter; the rule is `oh3-sheets/src/enter.rs::enter_saves`, shared with the studio and
entry sheets); with a pattern swatch focused Enter picks it and does not save (Space picks too). The five swatches are
Tab stops, in order, between the name field and Cancel, then the checkbox (Space ticks it; Enter on it toggles it too
and does not save) and the info icon (Enter or Space opens its popup, Enter does not save). The order is: name, five
swatches, checkbox, icon, Cancel, Save. Escape closes the icon's popup first, then cancels the sheet; a click outside
does nothing. In the delete dialog Escape cancels and Enter does nothing. Row buttons are Tab stops, the grip is not.

## Code
`crates/oh3-app/src/pages/entry_types.rs` (the tab; tests in `pages/entry_types/tests.rs`),
`crates/oh3-ui/src/widgets/ordered_list.rs` (shared list; `Leading` is the dot or the swatch),
`crates/oh3-ui/src/widgets/pattern_swatches.rs` (the picker), `crates/oh3-ui/src/type_patterns.rs` (`swatch`, the grey,
names), `oh3-sheets/src/type_sheet.rs` (sheet with the checkbox, `save_outcome`,
`shared_with`; separate from `oh3-sheets/src/sheet.rs` because its fields and checks differ; both use
`oh3-sheets/src/name_field.rs` for the name field, the Enter rules and the hint line),
`oh3-sheets/src/confirm.rs` (`Target::{Studio, Type, Entry, Booking, Customer}`),
`oh3-sheets/src/lib.rs` (`Dialogs`: `open_new_type`, `open_edit_type`, `ask_delete_type`; the question of
an opened delete dialog, the count, which it sends first in `show`), `pages/configuration.rs` (tabs),
`pages/mod.rs` (`PageContext::reordered_types`), `app.rs`
(`reorder_types`, forgetting the count), `oh3_core::ConfigTab::EntryTypes`; strings `type.*` and
`nav.entry_types` in `locales/app.toml`.
