# Studios

A studio is a room the photo studio rents out: an id, a name and a colour (Colour, below). Studios are listed in the
order the user arranged them by dragging (Reorder, below).

## Behaviour
- **Studios page:** an inset-grouped list (ADR 0009; the list itself is the shared `widgets/ordered_list.rs`, which the
  entry types tab uses too, `entry-types.md`): a rounded card (the sidebar's fill, so it stands out from the page
  in both themes) with one 48-pt row per studio in the confirmed order and the add row last, 1-pt separators inset 16 pt
  from the left (also before the add row, none after it). A row starts with a leading slot at the 16-pt text inset, as
  wide as the add row's plus, with a 12-pt dot in the studio's colour centred in it; the name (one line, truncated with
  "…") starts 8 pt after the slot. Dot and name are one button that opens the studio's detail page: Space/Enter work on
  focus, and it highlights on hover. Right of the name: a pencil ("A bearbeiten"/"Edit A") opening the edit sheet and a
  trash in the destructive red ("A löschen"/"Delete A") asking to delete, each 44 x 44 pt; at the right end the drag
  grip (Reorder, below). The add row ("Studio hinzufügen"/"Add studio", plus and text in the accent colour; the plus
  centred in the same slot, so its text starts where the names do) opens the new-studio sheet; the page stays. Without
  studios the weak hint "Noch keine Studios"/"No studios yet" shows above the card, which then holds only the add row.
  The whole page, header included, scrolls vertically, with egui's solid scroll bar right of the card (the floating one
  would lie over the grips); a row or button that gains keyboard focus scrolls into view. The list shows the last
  confirmed state, or a dropped new order until the worker confirms it (below).
- **Name rule:** 1 to 100 characters after trimming; control characters become spaces; several studios may share a
  name (`oh3_core::StudioName`).
- **Add:** with the Studios submenu open, the row "Studio hinzufügen"/"Add studio" at its end opens the sheet "Neues
  Studio"/"New studio" (`navigation.md`).
- **Edit / delete:** a studio's detail page shows a 20-pt dot in the studio's colour left of its title, centred on the
  title's first line (the title still wraps), and has "Bearbeiten"/"Edit" (pencil) and "Löschen"/"Delete" (trash,
  destructive red) in its header, both at least 44 pt tall. Edit opens the sheet "Studio bearbeiten"/"Edit studio"
  with the current name and colour.
- **The sheet:** a modal centred over a dimmed backdrop, about 480 pt wide (narrower in a narrow window); everything
  behind it is blocked. Same layout as the delete confirmation: the title at the top, left-aligned and wrapping, then
  the label "Name" and a full-width text field (at least 44 pt tall, at most 100 characters, focused on open). While the
  text is no valid name "Bitte einen Namen eingeben"/"Please enter a name" shows below the field. Below that the label
  "Farbe"/"Colour" and the eight colour swatches (Colour, below). The button row is at the end, right-aligned:
  "Abbrechen"/"Cancel", then the emphasised "Speichern"/"Save" (disabled while the name is invalid); each button at
  least 128 x 44 pt, wider if its label needs it (`dialogs/buttons.rs`, shared with the confirmation). Focus order:
  field, the eight swatches, Cancel, Save. The hint's line stays reserved while the name is valid, so the sheet does not
  change height. Saving sends Add (a new studio: the name and the chosen colour) or Update (an edit: the name and the
  chosen colour); an edit whose trimmed name and colour equal the studio's closes without a command. The sheet closes at
  once; the result shows when the storage worker's list arrives.
- **Keys:** Enter saves whenever the name is valid and no other widget had focus at the start of the frame (in the
  field, or after a click on the backdrop took the focus away); with a swatch focused, Enter (like Space) only picks
  that colour and the sheet stays open; with Cancel or Save focused, Enter presses that button. The frame in which the
  sheet opens ignores Enter, because that Enter may be the one that pressed the button opening it. Escape cancels. A
  click outside the sheet does nothing, so typed text is not lost by a stray click.
- **Delete confirmation:** a modal "Studio löschen?"/"Delete studio?" naming the studio (as it was when the dialog
  opened) and saying it is deleted permanently and cannot be undone. Opening it asks the worker to count the studio's
  entries (`CountEntries`, once); when the count for this studio arrives a second line says "Sein 1 Kalendereintrag wird mit
  gelöscht."/"Its 1 calendar entry will be deleted too." or "Seine n Kalendereinträge werden mit gelöscht."/"Its n calendar entries will be
  deleted too."; none for 0 entries or while the count has not arrived (a count of another target is ignored, and
  a count from before the opening never shows: the app forgets the last count when a dialog opens). The line's height
  is reserved from the start, so the buttons do not move when it arrives. Buttons in the shared row, right-aligned:
  "Abbrechen"/"Cancel" (emphasised, the default) and "Löschen"/"Delete" in the destructive red. Escape cancels; Enter
  does nothing (no button has focus); a click outside does nothing. Deleting sends Delete; when the worker's new list
  arrives the Studios page opens (`navigation.md`, deleted-studio rule). Rule: `docs/safety.md`.
- **Error banner:** when the storage worker reports a failure, a banner sits above the page header: a warning
  icon, "Die Änderung konnte nicht gespeichert werden."/"The change could not be saved." for a failed command, or
  "Die Daten konnten nicht geladen werden."/"The data could not be loaded." when the list could not be read
  (at start, after a command, or the worker could not start), the technical text below in
  small weak type, and a close button ("Meldung schließen"/"Dismiss message", 44 × 44 pt). A newer failure replaces
  the text; closing clears it. Not shown on the startup error screen.
- The view shows the last list the worker confirmed; only a reorder is shown before it is confirmed (ADR 0008).

## Colour
- **Palette:** every studio has one of eight colours (ADR 0012), in this order: Rot/Red, Orange, Gelb/Yellow,
  Grün/Green, Türkis/Teal, Blau/Blue, Lila/Purple, Pink. A new studio is blue. Each colour has a light and a dark value
  (`studio_colors.rs`, table in ADR 0012); red is the destructive red. A theme switch recolours swatches and dots in the
  same frame.
- **Picker:** in the sheet, one row of eight swatches in palette order, wrapping when the sheet is narrow. A swatch is
  a filled circle 32 pt across in a 44 x 44 pt hit area, spaced by egui's item spacing. The selected one has a 2-pt
  ring in the text colour with a 2-pt gap around the circle and a Phosphor check in its middle: black or white
  by APCA contrast with the fill (white on red, blue, purple, pink and light teal, black on the rest; ADR 0021). A hovered or focused swatch gets the
  rows' icon-button highlight (inset 4 pt in its hit area), the ring on top.
- **Selection:** the sheet starts with blue (new) or the studio's colour (edit). A click, or Space/Enter on the focused
  swatch, picks a colour; it only changes the sheet's choice: Save stores it, Cancel and Escape drop it. Every swatch
  is a Tab stop. AccessKit sees each as a radio button named after its colour ("Rot"/"Red", …) with its selected
  state.
- **Dots:** the colour shows as a filled dot before the studio's name: 10 pt in the sidebar's studio rows, 12 pt in the
  Studios page's rows (half opacity while the row is dragged), 20 pt before the detail page's title. The dots are
  decorative: the rows' accessible names are the names alone.

## Reorder
- **Grip:** every studio row (not the add row) ends in a grip: six dots (Phosphor `DOTS_SIX_VERTICAL`) in the colour
  and size of the pencil, centred in a hit area 44 pt wide and as tall as the row (48 pt). Accessible name "A
  verschieben"/"Move A" (role Button). It is no Tab stop: there is no keyboard reorder (`ideas/studio-list-extras.md`).
  The cursor is an open hand over the grip and a closed hand while dragging.
- **Only the grip drags.** The grip senses only drags, so a press on it starts the drag at once (no click delay); a
  press and release without moving drops it on its own place, which does nothing. A press that moves on the name, the
  pencil or the trash never moves a row; whether it still counts as a tap is egui's rule (moved at most 6 pt; any
  length, `style::apply`). On a touch screen a drag elsewhere on the page scrolls it; a drag on a grip never does.
- **While dragging:** the dragged row stays in place, dimmed: filled with the rows' hover highlight
  (`widgets.hovered.weak_bg_fill`, inset like it) with its name in the weak text colour and its colour dot at half
  opacity. A 2-pt line in the accent
  colour (`visuals.hyperlink_color`, as the add row) spans the card's width at the drop place: the gap between rows
  nearest the pointer's height (only the height counts, not where the pointer is across the window: above the first
  row, between two rows, or below the last studio, never after the add row). A pointer above the card means the first
  place, one over the add row or below the card the last. No line while the drop would not change the order (the gaps
  right above and below the dragged row).
- **Drop:** releasing over a new place shows the new order at once, on the page and in the sidebar, and sends Reorder
  with all studio ids in the new order, once. Dropping on its own place sends nothing. Escape during the drag cancels
  it (egui ends the drag): no line, no command, the order unchanged, also when the button is released afterwards.
  Only the release of the press that started the drag drops. When the window loses the focus mid-drag (Alt/Cmd-Tab)
  or a new press comes while dragging (the release was lost outside the window), the drag is cancelled the same way:
  no command, the dimmed row and the line gone; that new press works as usual.
- **Confirmation:** the worker answers with the stored list, which replaces the shown order; after a failure (the
  ids no longer match the stored studios, or the database failed) the error banner shows and the old order comes back
  with the worker's list, or at once when there is no worker any more. A list from an earlier command that arrives between the drop and the reorder's answer briefly
  shows the old order; accepted, the reorder's own answer follows.
- Not supported: reorder by keyboard, autoscroll while dragging near the page's edge, reorder in the sidebar
  (`ideas/studio-list-extras.md`). Nothing about a drag is stored; it lives in egui's drag state for the frame.

## Code
`crates/oh3-app/src/dialogs/` (sheet, confirmation, `Dialogs` state; `name_field.rs`: the name field, Enter rules and
hint line the studio and entry type sheets share), `widgets/banner.rs`, `widgets/swatches.rs` (the colour picker),
`studio_colors.rs` (the colours' values, names, check colour and the dot), `style.rs` (the rows' leading slot shared by
the dot and the add row's plus, wider when the list leads with the entry types' swatches), `pages/studio_detail.rs`, `pages/studios.rs` (the page: builds the rows; its view
tests are in `pages/studios/tests.rs`, `dot_tests.rs` and `scroll_tests.rs`), `widgets/ordered_list.rs` (the list: card,
rows, add row, scroll), `widgets/list_row.rs` (shared with the table: pencil and trash, highlight, separator) and
`widgets/ordered_list/drag.rs` (grip, insertion line, `drop_gap` and `new_index`: where a drop lands; view tests of the
list's look and drag stay in `pages/studios/*tests.rs`, which run through the page), `oh3_core::moved` (the new order),
`pages/mod.rs` (`PageContext::reordered` hands the order to the app), `sidebar.rs` (the add row), `app.rs` (draws banner
and dialogs, applies a dropped order and sends the commands); strings `studio.*`, `color.*`, `action.*`, `banner.*` in
`locales/app.toml`.
