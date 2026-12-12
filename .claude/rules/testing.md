---
paths:
  - "crates/**/*.rs"
  - ".config/nextest.toml"
---

# Testing

Implementers: read this before planning tests, not only when a test file opens.

- Red before green: each test fails on its assertion before its code exists. A compile error or a `todo!()` panic is
  not red. A test that passes at once gets a sharper input, never a weaker assertion.
- Guards, filters and wiring lines get their test last, one at a time, so the red proves only that guard decides.
- A fix starts with a test that fails on the unfixed code.
- After the last commit of a package run `.claude/scripts/mutation-check.sh`; every survivor is killed by a better
  test, removed as dead code, or accepted in `.claude/mutants/accepted.tsv` with the input that cannot tell it apart.
  "No test reaches it" is a gap, not an equivalence. Add `--ui` when the diff touches startup wiring (`main.rs`,
  `App::ui`, data-dir resolution).
- Lowest level first: logic in `oh3-core` or plain functions; views get one egui_kittest test per view→logic call.
  Window tests (`crates/*/tests/window_*.rs`, `#[ignore]`) only for what needs a real window.
- Grep for the function and the asserted message before adding a test; extend the existing one. Same test with other
  inputs: `rstest` cases, not copies.
- Never a fixed sleep: wait on a signal or poll with a deadline. Delays and debounces are constructor parameters with
  the real default.
- Fakes behave like the real thing on every case a test relies on; a `//` comment names how that was checked.
- Test names claim only what they assert. A test counting a registry compares with the registry, not a literal.
- Tests use temp dirs (`tempfile`), never the user's home or data dir; compare paths canonicalized (macOS `/private`).
