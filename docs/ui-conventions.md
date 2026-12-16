# UI conventions

## Strings
- Every user-visible string comes from `crates/oh3-app/locales/app.toml` via `t!("key")`, with German and English.
- Keys are dotted, grouped by view: `window.title`, `startup.db_error`.
- The language follows the Display setting (System = the OS locale: `en*` → English, otherwise German; ADR 0010).

## Theme
- The theme follows the Display setting (System = the OS theme; ADR 0010). Prefer `ui.visuals()` semantic colours.
  Every hard-coded colour has a dark and a light value. Studio colours come from `crates/oh3-app/src/studio_colors.rs`
  (a light and a dark value each, ADR 0012), chosen by `visuals.dark_mode`. Colours are verified only in the real app,
  in both themes.

## Touch-ready
- The app is built for touch as well as mouse (ADR 0009): sizes come from `crates/oh3-app/src/style.rs` (text sizes,
  `MIN_TOUCH` 44 pt, sidebar and row heights); never hard-code a size a constant there already names.
- Every tap target is at least 44 × 44 pt; egui widgets get that from `spacing.interact_size`, custom widgets check
  it themselves. The calendar is the exception (ADR 0009): month chips are 20 pt tall, the resize handles of a block
  are at most 8 pt, and a short block is as tall as its time. The target that is large enough lies behind them: the
  entry sheet a click opens, or the day's cell (44 pt or more) in the month view.
- Icons come from egui-phosphor (Regular). Every icon-only button gets a translated accessible name; a custom widget
  reports role, label and selected state with `Response::widget_info`.
- Pages start with `pages::header` (title left, actions right).

## Long-running work
- Blocking I/O and heavy work never run in `ui()`. Run them on a worker thread and send results back via a
  channel, then `ctx.request_repaint()`.
- Database access goes through the store (`crates/oh3-app/src/store.rs`, ADR 0008): views send commands and read the
  last confirmed list; only the storage worker thread touches SQLite. A new command names the lists it may change in
  `store/lists.rs`.
- A sheet that waits for its save uses `SaveState` and `WaitingSheet` (`crates/oh3-app/src/dialogs/saving.rs`).

## Storing state
- Domain data goes into the SQLite database (`oh3-storage`). Preferences (language, theme, the mode, hours and weeks of the
  Overview's calendar and of the studio pages) and window geometry go through eframe persistence into `settings.ron`
  in the data folder (ADR 0010).
