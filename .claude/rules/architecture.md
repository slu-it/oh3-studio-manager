---
paths:
  - "crates/**/Cargo.toml"
  - "crates/*/src/lib.rs"
  - "Cargo.toml"
---

# Architecture

- Dependency direction: `oh3-app` → `oh3-core`, `oh3-storage`. Library crates never depend on `oh3-app`, egui or
  eframe; `oh3-core` depends on no other workspace crate and does no file, network or database I/O; only the ids'
  `new()` (`StudioId`, `EntryId`, `EntryTypeId`, `CustomerId`, `BookingId`) read the clock and OS randomness
  (ADR 0011). Table: `docs/architecture.md`.
- `pub` only for what another crate uses; otherwise `pub(crate)` or private.
- A new crate or dependency gets its row in `docs/architecture.md` in the same commit.
