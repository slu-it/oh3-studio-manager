---
paths:
  - "crates/**/*.rs"
  - ".config/nextest.toml"
---

# Testing

Implementers: read this before planning tests, not only when a test file opens.

- Red before green: each test fails on its assertion before its code exists, shown with `prove-red.sh`. A compile
  error or a `todo!()` panic is not red. A test that passes at once gets a sharper input, never a weaker assertion.
- Guards, filters and wiring lines get their test last, one at a time, so the red proves only that guard decides.
- A fix starts with a test that fails on the unfixed code.
- Every mutant surviving `mutation-check.sh` is killed by a better test, removed as dead code, or accepted with the
  input that cannot tell it apart. "No test reaches it" is a gap, not an equivalence: it goes to
  `.claude/mutants/gaps.tsv` with the reason, only after the reviewer named no test that kills it.
- Lowest level first: logic in `oh3-core` or plain functions; views are thin, with one egui_kittest test per
  view→logic call.
  Window tests (`crates/*/tests/window_*.rs`, `#[ignore]`) only for what needs a real window.
- Grep for the function and the asserted message before adding a test; extend the existing one. Same test with other
  inputs: `rstest` cases, not copies.
- Never a fixed sleep: wait on a signal or poll with a deadline. Delays and debounces are constructor parameters with
  the real default.
- Fakes behave like the real thing on every case a test relies on; a `//` comment names how that was checked.
- An assertion must reject the broken state too: "the focus is on something below the field" also held for hidden
  fields. Name the exact widget, position or value.
- "The widget is not there yet" is red for the first test of a view only; every other test of it is shown red by breaking the
  line it is named for.
- Layers (sheet, popup, dialog): test the frame in which one opens or closes, with the key still held, not only before and after.
- Test names claim only what they assert. A test counting a registry compares with the registry, not a literal.
- cargo-mutants does not mutate code inside closures (e.g. the eframe creator in `main.rs`): wiring there needs a
  window test that fails without it.
- cargo-mutants does not delete single statements: a call made only for its side effect (`state.hidden();`) needs a test
  shown red with that line removed.
- A window test polls with a deadline for what the eframe creator makes (the database, a backup file): the window
  exists before the creator runs.
- Window tests read pixels through Composite (`tests/common` `WindowCapture`), never from the screen: parallel tests
  and mutation jobs share one display.
- Tests use temp dirs (`tempfile`), never the user's home or data dir; compare paths canonicalized (macOS `/private`).
- An `accepted.tsv` entry matches every mutant with that text in the function, whatever its line: make an equivalent
  mutant's text unique (extract a plain `fn`) before accepting it, or it hides real survivors beside it.
- A test for one failing read breaks only that read: a fixture that breaks a shared table (dropping it) also fails the
  reads beside it and hides whether each one's error is handled. Find an input only the named read refuses.
- Code that reads a time zone (JS dates, the visitor's clock) is tested in zones far from the sandbox's
  (`TZ=Europe/Berlin`) and CI's (UTC), one behind and one ahead of UTC: both give the same answers for local and UTC
  getters.
- `test_support::focused_name` reads the accesskit label; a `Label`'s text is its value. "The focus is not on that
  label" is asserted by the focused node's role (`Role::Label`), or it cannot fail.
