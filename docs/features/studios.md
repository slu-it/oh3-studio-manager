# Studios

A studio is a room the photo studio rents out: an id and a name. Studios are listed in the order the user arranged
them (the Studios page and drag-to-reorder follow in later packages).

## Behaviour
- **Name rule:** 1 to 100 characters after trimming; control characters become spaces; several studios may share a
  name (`oh3_core::StudioName`).
- **Add:** with the Studios submenu open, the row "Studio hinzufügen"/"Add studio" at its end opens the sheet "Neues
  Studio"/"New studio" (`navigation.md`).
- **Edit / delete:** a studio's detail page has "Bearbeiten"/"Edit" (pencil) and "Löschen"/"Delete" (trash, destructive
  red) in its header, both at least 44 pt tall. Edit opens the sheet "Studio bearbeiten"/"Edit studio" with the
  current name.
- **The sheet:** a modal centred over a dimmed backdrop, about 480 pt wide (narrower in a narrow window); everything
  behind it is blocked. Header: "Abbrechen"/"Cancel" left, the title centred, "Speichern"/"Save" right. Body: the
  label "Name" and a full-width text field (at least 44 pt tall, at most 100 characters, focused on open).
  While the text is no valid name Save is disabled and "Bitte einen Namen eingeben"/"Please enter a name" shows
  below the field. Saving sends Add (new) or Rename (edit); an edit whose trimmed name equals the current one closes
  without a command. The sheet closes at once; the result shows when the storage worker's list arrives.
- **Keys:** Enter saves whenever the name is valid and no other widget had focus at the start of the frame (in the
  field, or after a click on the backdrop took the focus away); with Cancel or Save focused, Enter presses that
  button. The frame in which the sheet opens ignores Enter, because that Enter may be the one that pressed the button
  opening it. Escape cancels. A click outside the sheet does nothing, so typed text is not lost by a stray click.
- **Delete confirmation:** a modal "Studio löschen?"/"Delete studio?" naming the studio (as it was when the dialog
  opened) and saying it is deleted permanently and cannot be undone. Buttons right-aligned: "Abbrechen"/"Cancel"
  (emphasised, the default) and "Löschen"/"Delete" in the destructive red. Escape cancels; Enter does nothing (no
  button has focus); a click outside does nothing. Deleting sends Delete; when the worker's new list arrives the
  Studios page opens (`navigation.md`, deleted-studio rule). Rule: `docs/safety.md`.
- **Error banner:** when the storage worker reports a failed command, a banner sits above the page header: a warning
  icon, "Die Änderung konnte nicht gespeichert werden."/"The change could not be saved.", the technical text below in
  small weak type, and a close button ("Meldung schließen"/"Dismiss message", 44 × 44 pt). A newer failure replaces
  the text; closing clears it. Not shown on the startup error screen.
- The view shows the last list the worker confirmed; nothing is changed optimistically (ADR 0008).

## Code
`crates/oh3-app/src/dialogs/` (sheet, confirmation, `Dialogs` state), `widgets/banner.rs`, `pages/studio_detail.rs`,
`sidebar.rs` (the add row), `app.rs` (draws banner and dialogs, sends the commands); strings `studio.*`, `action.*`,
`banner.*` in `locales/app.toml`.
