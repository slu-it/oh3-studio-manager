---
paths:
  - "crates/**/Cargo.toml"
  - "crates/*/src/lib.rs"
  - "Cargo.toml"
---

# Architecture

- Dependency direction: `oh3-app` → `oh3-sheets` → `oh3-calendar` → `oh3-ui` → `oh3-upload` → `oh3-website` →
  `oh3-core`, and `oh3-ui` → `oh3-storage` (ADR 0022, ADR 0026, ADR 0027). A UI crate never depends on one above it, also not in its tests.
  `oh3-core` and `oh3-storage` never depend on a UI crate, egui or eframe; `oh3-core` depends on no other workspace
  crate and does no file, network or database I/O; only the ids' `new()` (`StudioId`, `EntryId`, `EntryTypeId`,
  `CustomerId`, `BookingId`) read the clock and OS randomness (ADR 0011). Table: `docs/architecture.md`.
- `pub` only for what another crate uses (and `pub mod` on its path); otherwise `pub(crate)` or private; no re-export
  shims that keep an old path alive (a crate may offer its API at its root through `pub use`). Test hooks are `pub`
  under `cfg(any(test, feature = "test-support"))` and get an `exclude_re` entry in `.cargo/mutants.toml`; a crate
  above enables `test-support` only in `[dev-dependencies]` (ADR 0022).
- A crate that uses `t!` has `rust_i18n::i18n!("../../locales", fallback = "de");` at its root and a `build.rs`
  printing `cargo:rerun-if-changed=../../locales` (ADR 0005, ADR 0022).
- A new crate or dependency gets its row in `docs/architecture.md` in the same commit.
