# 0007. CI, packaging and tag-based release

- **Status:** Accepted
- **Date:** 2026-12-12

## Context

The user develops on a Mac, agents in a Linux sandbox, and tests the app by hand on the Mac. Failed CI runs are
analysed from files downloaded into `tmp/`. The studio needs installable test builds from `master` and, later,
releases. There is no Apple developer account yet. The workflows cannot run in the sandbox; the scripts can.

## Decision

- **One reusable workflow** `.github/workflows/build.yml` (`workflow_call`, inputs `package`, `include-sha`) holds
  the test and package jobs. `ci.yml` (push to `master`, pull requests) and `release.yml` (tags `v*`) call it. It
  outputs the package base names so the release can download the artifacts.
- **Runners:** `ubuntu-24.04` (x86_64) and `macos-15` (arm64). Tests: `cargo fmt --check`, `cargo clippy ... -D
  warnings`, `cargo nextest run --profile ci` on both; on Linux additionally the window tests under `xvfb-run -a`
  (profile `ui-ci`, `LIBGL_ALWAYS_SOFTWARE=1`) and `packaging/test-packaging.sh`. JUnit files and logs go to the
  artifacts `test-reports-linux` / `test-reports-macos` (always, 7 days).
- **Toolchain** comes from `rust-toolchain.toml` via `rustup toolchain install`; no toolchain action that could
  override the pin (ADR 0002).
- **Actions are pinned by full commit SHA** (version in a comment), updated deliberately:

  | Action | Version | SHA |
  |---|---|---|
  | actions/checkout | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
  | actions/upload-artifact | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
  | actions/download-artifact | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
  | Swatinem/rust-cache | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
  | taiki-e/install-action (cargo-nextest) | v2.91.1 | `062d82859d20a0f57c83c675991076a8024f2d02` |

- **Packaging by hand-written scripts** in `packaging/` instead of cargo-bundle or cargo-packager: no extra tool to
  install or trust, every step visible, and the `.app` is three files (`Info.plist`, the binary,
  `Resources/AppIcon.icns` from ADR 0020). The scripts are testable on Linux
  (`test-packaging.sh`, `package-macos.sh --app-only`).
- **Signing:** only an ad-hoc signature (`codesign --force --deep --sign -`), so Apple Silicon shows "unverified
  developer" and offers "Open Anyway" rather than "damaged". No signing identity, no notarization.
- **Builds from `master`** keep their package artifacts 7 days, names include the first 7 characters of the commit.
- **Release:** pushing a tag `v*` runs `release.yml`. `validate` runs `packaging/check-tag.sh`: strict semver with `v`
  prefix and tag without `v` equals the workspace version, else the run fails. Then tests and packages (names
  without sha) run, and `publish` (the only job with `contents: write`) creates the GitHub Release with the three
  files, `--verify-tag`, generated notes, `--prerelease` for versions with a `-` suffix. Release runs are never
  cancelled. The publish step refuses an empty version.
- **Shell:** every workflow with `run:` steps sets `defaults.run.shell: bash`. Without it GitHub runs `bash -e`
  without `pipefail`, and a failing `check | tee` step passes (a reusable workflow's default is not inherited by
  its caller).
- **macOS:** `MACOSX_DEPLOYMENT_TARGET=11.0` for the builds, matching `LSMinimumSystemVersion`. The bundle version
  is the numeric `X.Y.Z` of the workspace version (Apple allows no pre-release suffix there).
- **Linux:** the binary links the glibc of ubuntu-24.04 (2.39), so it needs that or newer.

## Consequences

- The workflows, the dmg and the app on a real Mac are unverifiable in the sandbox; the user sees them when pushing,
  tagging and installing (`docs/releasing.md`).
- Users see the Gatekeeper warning on first start until signing and notarization are added (needs a developer
  account; a later ADR). The app icon: ADR 0020.
- Linux builds do not run on distributions older than ubuntu-24.04; a musl or older-glibc build is a later option.
- Action versions go stale; bump them in one commit and update the table.
