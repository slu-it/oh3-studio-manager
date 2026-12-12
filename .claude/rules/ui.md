---
paths:
  - "crates/oh3-app/**"
---

# UI (egui)

- View tests follow the pattern in `crates/oh3-app/src/app.rs` (`Harness::new_ui_state` on `show(ui)`).
- Every user-visible string comes from `crates/oh3-app/locales/app.toml` via `t!("key")` with `de` and `en`.
- No blocking I/O or heavy work in `ui()`: worker thread + channel + `ctx.request_repaint()`.
- Prefer `ui.visuals()` colours; a hard-coded colour needs a dark and a light value. Colours and layout are verified
  only in the real app (`run-app.sh --theme dark|light`), by the main session; subagents list what needs a look.
- Run tests through `verify.sh`, never `cargo test` (the i18n locale is process-global; ADR 0005).
