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

The `prepare-release` skill does the agent's part: it checks the migrations, sets the version, updates the docs, runs
the full gate and commits. By hand, that is `version` under `[workspace.package]` in `Cargo.toml` (e.g. `0.2.0`, or
`0.2.0-rc.1` for a pre-release) and `cargo update --workspace --offline`, so that `Cargo.lock` follows (`--locked`
refuses that update).

Then push and tag:

```
git push origin master
git tag v0.2.0 && git push origin v0.2.0
```

There is no need to wait for the master run: the release run tests on Linux and macOS itself and publishes only if they
pass. If it fails, nothing is published; fix the cause on `master` and move the tag (`git tag -f`, `git push -f origin
v0.2.0`). Once the GitHub Release exists, its tag never moves: the fix is a new patch version.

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

### Releases that migrate

The way back is closed by each release that migrates: once it has opened the database, an older release refuses the
file as too new (ADR 0003).

| Release | Migrations |
|---|---|
| 1.1.0 | 2 (the configurable staffing break, ADR 0018), 3 (the planning role of the entry types, ADR 0023) |
| 1.2.0 | 4 (the rest days, ADR 0028) |

Before the first start of such a release:

1. With the app closed, copy the data folder (below) somewhere safe and keep the copy until the new release has run for
   a while.
2. Install the release on every machine that opens the same data before any of them starts it.

From 1.1.0 on, the app also writes a `pre-update` backup into the backup folder before it migrates an older database
(ADR 0024). An older release cannot restore a backup the newer one wrote. If the app reports an error at the start, keep
the database and send the error text.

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
