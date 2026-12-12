---
paths:
  - "crates/oh3-app/**"
---

# UI (egui)

- Views are thin: logic goes into `oh3-core` or a plain function with unit tests; each view→logic call gets one
  egui_kittest test (see `crates/oh3-app/src/app.rs` tests for the pattern).
- Every user-visible string comes from `crates/oh3-app/locales/app.toml` via `t!("key")` with `de` and `en`.
- No blocking I/O or heavy work in `ui()`: worker thread + channel + `ctx.request_repaint()`.
- Prefer `ui.visuals()` colours; a hard-coded colour needs a dark and a light value. Colours and layout are verified
  only in the real app (`run-app.sh --theme dark|light`), by the main session; subagents list what needs a look.
- kittest tests set the locale with `rust_i18n::set_locale`; that is global, which is safe only because nextest runs
  each test in its own process. Run tests through `verify.sh`, not `cargo test`.
