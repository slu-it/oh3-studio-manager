# Releasing

How a version of OH3 Studio Manager gets built and published. Background: [ADR 0007](adr/0007-ci-packaging-release.md).

## Master builds

Every push to `master` runs the tests on Linux and macOS and, if they pass, uploads three artifacts to the workflow
run (Actions tab, kept 7 days):

- `oh3-studio-manager-<version>-<sha7>-linux-x86_64.tar.gz`
- `oh3-studio-manager-<version>-<sha7>-macos-arm64.tar.gz` (plain binary)
- `oh3-studio-manager-<version>-<sha7>-macos-arm64.dmg` (app bundle plus `Applications` link)

Pull requests run the same tests but build no packages. When a run fails, the artifacts `test-reports-linux` and
`test-reports-macos` hold the JUnit files and logs; download them into `tmp/` (see the `ci-failure` skill).

## Making a release

1. Set `version` under `[workspace.package]` in `Cargo.toml` (e.g. `0.2.0`, or `0.2.0-rc.1` for a pre-release);
   run `cargo update --workspace --offline` so `Cargo.lock` follows (`--locked` refuses that update), commit and
   push to `master`.
2. Wait for the master run to pass.
3. `git tag v0.2.0 && git push origin v0.2.0`

The tag must be strict semver with a `v` prefix and equal the workspace version without the `v`; otherwise the
`release` workflow stops in its first job. Check locally: `packaging/check-tag.sh v0.2.0`.

The workflow then runs the tests again, builds the three packages (names without `<sha7>`) and creates a GitHub
Release "OH3 Studio Manager 0.2.0" with the three files and generated notes. A version with a `-` suffix is marked
as pre-release. Release files do not expire.

Local checks of the scripts: `packaging/test-packaging.sh`.

After changing `packaging/icon/AppIcon.svg`, run `packaging/icon/make-icons.sh` (needs `rsvg-convert`) and commit both
outputs, `packaging/macos/AppIcon.icns` and `crates/oh3-app/assets/app-icon.png` (ADR 0020).

Release 1.0.0 (2026-12-18) is the first live version: the studio works with it, so its database and settings hold
real data. Since then `MIGRATIONS` (`crates/oh3-storage/src/migrations.rs`) is append-only: a released migration is
never edited or reordered, because the studio's database already ran it (ADR 0003, ADR 0019). Every later release
must open the data of every earlier one; deleting the database is no longer a way out.

The way back is closed by each release that migrates: once it has opened the database, an older release refuses the
file as too new (ADR 0003). The first such release is 1.1.0: it brings migration 2 (the configurable staffing break,
ADR 0018) and migration 3 (the planning role of the entry types, ADR 0023). The release after 1.1.0 closes it again: it
brings migration 4 (the rest days, ADR 0028). Before the first start of either release, every machine that opens the
same data gets that build. From 1.1.0 on, the app writes a `pre-update` backup into the backup folder before it
migrates an older database (ADR 0024). An older release cannot restore a backup the newer one wrote; a copy of the data folder made with the app closed is still kept until the new
release has run for a while.

## First start of an unsigned build on macOS

The builds are only ad-hoc signed (no Apple developer account yet), so macOS warns once.

1. Open the `.dmg`, drag `OH3 Studio Manager` onto `Applications`.
2. Double-click the app in Applications. macOS says it cannot verify the developer; close the dialog.
3. Open System Settings > Privacy & Security, scroll to the message about "OH3 Studio Manager" and click
   "Open Anyway"; confirm.

If macOS claims the app is damaged or nothing helps, remove the download quarantine flag:

```
xattr -dr com.apple.quarantine "/Applications/OH3 Studio Manager.app"
```

## Where the data lives

- macOS: `~/Library/Application Support/de.oh3-studios.manager/`
- Linux: `~/.local/share/oh3-studio-manager/` (`$XDG_DATA_HOME/oh3-studio-manager`)

Replacing the app never touches this folder.
