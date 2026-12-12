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
- Errors are typed with `thiserror` in library crates; `anyhow` only in `oh3-app` at the edge.
- Versions only in the workspace `Cargo.toml` `[workspace.dependencies]`; members use `name.workspace = true`. Grep
  the workspace before adding a crate you think is missing; every new dependency gets its row in
  `docs/architecture.md`.
- Exact rules, not heuristics: decide by what a value is (a flag, an expected value, a parsed structure), never by a
  time window or a text search.
- Keep files under ~500 lines; split by responsibility before adding to one near 550.
