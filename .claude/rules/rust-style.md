---
paths:
  - "crates/**/*.rs"
  - "**/Cargo.toml"
---

# Rust style

- Formatting and lints are the tools' job: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`. Don't fight them;
  an `#[allow]` needs a `//` reason on the line above.
- No `unwrap()`/`expect()`/`panic!` in production code; for a proven invariant use `expect("why it holds")` with an
  `#[allow(clippy::expect_used)]` and the proof in a comment.
- Errors are typed with `thiserror`; no catch-all error crate without a row in `docs/architecture.md`.
- Versions only in the workspace `[workspace.dependencies]`; members use `name.workspace = true`. Grep the workspace
  before adding a crate you think is missing.
- Exact rules, not heuristics: decide by what a value is (a flag, an expected value, a parsed structure).
- Keep files under ~500 lines; split by responsibility before adding to one near 550.
- Link a function in docs as [`name()`]: a bare [`name`] that is also a std macro (`line`, `matches`, `write`, …) is
  ambiguous and fails `cargo doc`, which `verify.sh <crate>` and `--changed` run after the tests (and `full-build.sh`
  for the whole workspace). So does a link from production docs to an item that exists only under `#[cfg(test)]`.
