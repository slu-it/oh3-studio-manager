---
paths:
  - "crates/oh3-app/**"
  - "crates/oh3-ui/**"
  - "crates/oh3-calendar/**"
  - "crates/oh3-sheets/**"
  - "locales/app.toml"
---

# UI (egui)

- View tests follow the pattern in `crates/oh3-ui/src/widgets/search_field/tests.rs` (`build_ui_state` wrapping
  `show(ui, …)`).
- Every user-visible string comes from `locales/app.toml` via `t!("key")` with `de` and `en`.
- No blocking I/O or heavy work in `ui()`: worker thread + channel + `ctx.request_repaint()`.
- Prefer `ui.visuals()` colours; a hard-coded colour needs a dark and a light value. Colours and layout are verified
  only in the real app (`run-app.sh --theme dark|light`), by the main session; subagents list what needs a look.
- Ids of rows, buttons, popups and scroll areas come from the record or a fixed name, never from a place in a list or egui's
  counter: a widget that comes or goes before them moves the focus or a press to the neighbour (`docs/ui-conventions.md`).
- State kept by egui (scroll offset, open popup) is shared by all records whose ids are equal: test with two records.
- Run tests through `verify.sh`, never `cargo test` (the i18n locale is process-global; ADR 0005).
- A line kept free so that buttons don't move reserves the tallest text it can show at the width it wraps at, not one
  line: test it with a text that wraps.
- What fits at a window size (which columns show, what is cut) is measured in the real app before it is asked or
  documented: the egui_kittest harness at the same size lays out a few points differently.
- A mark painted on a studio-coloured block or chip is shown on all eight studio colours, in both themes, in a mockup
  before it is built: a solid colour vanishes on the studio colour nearest it.
- In a line that may be cut at its end, the word that decides what it means comes first ("Überschneidung: 12:30 …").
- A list that grows with the data (studios, files) goes after a page's status and actions, never between them: with a
  few rows it pushes the button below the fold (Website tab, 2026-12-20).
- State the app keeps beside the data (settings, a password in memory, a running load) is swapped back in
  `start_again` after a restore, with a test; `with_state` builds it from defaults (the upload settings were wiped once).
