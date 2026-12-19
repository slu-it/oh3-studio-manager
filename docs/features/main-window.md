# Main window

## Behaviour
- Title "OH3 Studio Manager", initial size 1200×800, minimum 800×500, app id `oh3-studio-manager`.
- Theme and language follow the Display setting, System by default ([configuration](configuration.md)):
  `OH3_THEME=dark|light` overrides the theme (for checks); System language is English for `en*` OS locales, German
  otherwise (ADR 0005). The window size and position are remembered between runs (ADR 0010).
- Content: the sidebar and the open page ([navigation](navigation.md)), on the Overview with the panel of unpaid
  bookings at the right ([unpaid bookings](unpaid-list.md)); text sizes and hit areas follow the touch-ready style
  (ADR 0009).
- If the database cannot be opened, the window shows no sidebar, only "Die Datenbank kann nicht geöffnet werden" /
  "The database cannot be opened" and below it:
  - for a database from a newer app version: a hint to install the latest version, with the file's path;
  - otherwise: a generic text and the technical error in monospace.
  The app never modifies the file in that case (ADR 0003).

## Key bindings
Enter and Escape in the studio sheet (Enter saves, Escape cancels), Escape in the delete dialog (Enter does nothing
there), Space/Enter on focused rows and buttons: see `navigation.md` and `studios.md`.

## Code
`crates/oh3-app/src/{main,app,startup}.rs`, `crates/oh3-ui/src/{theme,style,settings}.rs`; strings in
`locales/app.toml`.
