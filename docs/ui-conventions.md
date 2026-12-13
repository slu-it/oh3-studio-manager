# UI conventions

## Strings
- Every user-visible string comes from `crates/oh3-app/locales/app.toml` via `t!("key")`, with German and English.
- Keys are dotted, grouped by view: `window.title`, `startup.db_error`.
- The language follows the OS locale (`en*` → English, otherwise German).

## Theme
- egui follows the system theme. Prefer `ui.visuals()` semantic colours. Every hard-coded colour has a dark and a
  light value. Colours are verified only in the real app, in both themes.

## Long-running work
- Blocking I/O and heavy work never run in `ui()`. Run them on a worker thread and send results back via a
  channel, then `ctx.request_repaint()`.
- Database access goes through the store (`crates/oh3-app/src/store.rs`, ADR 0008): views send commands and read the
  last confirmed list; only the storage worker thread touches SQLite.

## Storing state
- Domain data goes into the SQLite database (`oh3-storage`). Window geometry may use eframe persistence later (ADR).
