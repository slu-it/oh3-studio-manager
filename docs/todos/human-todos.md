# Human todos

Checks and decisions only the user can do (macOS, packaging, signing, real hardware). Newest section first.
Tick a box when done, or write a note under the item; notes become bug reports for the next round.

## 2026-12-13 — local-dev.sh

- [ ] On the Mac: `./local-dev.sh` opens the window; the data lands in `tmp/dev-data`, not in Application Support.
- [ ] `brew install watchexec`, then `./local-dev.sh --watch`: saving a `.rs` file closes and reopens the window;
      Ctrl-C stops everything. Note whether the restart time is acceptable.

## 2026-12-12 — Bootstrap round

### CI and release (never ran: the sandbox cannot run GitHub Actions)
- [ ] Push `master`. Check the `ci` run is green on Linux and macOS, and that it lists three package artifacts
      (`…-linux-x86_64.tar.gz`, `…-macos-arm64.tar.gz`, `…-macos-arm64.dmg`) kept for 7 days, plus `test-reports-*`.
- [ ] If anything is red: download the `test-reports-*` artifact into `tmp/` and say "CI failed" (skill `ci-failure`).
- [ ] Push a tag `v0.1.0` (`git tag v0.1.0 && git push origin v0.1.0`). Check the `release` run and that the GitHub
      Release "OH3 Studio Manager 0.1.0" has the three files attached.
- [ ] Optional: push a wrong tag (e.g. `v9.9.9`) to a throwaway branch commit and check the release run stops at
      "Validate tag". Delete the tag afterwards.

### On the Mac
- [ ] Open the dmg, drag "OH3 Studio Manager" to Applications, start it. Expect a Gatekeeper warning (unsigned);
      open it via System Settings › Privacy & Security › "Open Anyway". Note what macOS shows (steps in
      `docs/releasing.md`).
- [ ] The window opens with title "OH3 Studio Manager", empty, about 1200×800, in dark theme when macOS is dark and
      light when it is light. Sharp text on Retina.
- [ ] The database exists: `ls ~/Library/Application\ Support/de.oh3-studios.manager/` shows
      `oh3-studio-manager.sqlite3`.
- [ ] Language: with macOS set to English the app's texts are English, with German they are German (only visible in
      the error screen so far; see next item).
- [ ] Optional error screen: quit the app, run
      `sqlite3 ~/Library/Application\ Support/de.oh3-studios.manager/oh3-studio-manager.sqlite3 'PRAGMA user_version=99'`,
      start the app: it must show "Die Datenbank kann nicht geöffnet werden" with an update hint. Then reset with
      `… 'PRAGMA user_version=0'`.
- [ ] `cargo run` works natively on the Mac (rustup installs the pinned toolchain 1.100.1 on first use).

### Decide
- [ ] Decide: an app icon (the .app has none yet; macOS shows a generic icon).
- [ ] Decide: when to set up signing and notarization (Apple Developer account), before the first productive use.
