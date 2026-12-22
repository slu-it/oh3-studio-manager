---
name: prepare-release
description: Prepare a release of OH3 Studio Manager (version, docs, full gate, commits) and hand the user the push and tag commands. Use when the user asks to prepare, make or cut a release or names a new version to release.
---

# Prepare a release

The agent does everything up to the commits; the user pushes and tags at once. Background: `docs/releasing.md`.

1. **Check the start.** On `master`, clean tree, no agent worktree with unmerged work (`git worktree list`), no round
   in progress. The last release is `git describe --tags --abbrev=0`. Reports in `tmp/test-reports-*` newer than it:
   make sure their failures are fixed (`ci-failure` skill). Anything open: say so and stop.
2. **Version.** The user names it. If not, propose one from `git log --oneline <last tag>..HEAD` and ask: minor for
   features or a migration, patch for fixes only. It must be higher than the last tag and have no tag yet.
3. **Migrations.** `git diff <last tag>..HEAD -- crates/oh3-storage/src/migrations.rs`: entries may only be appended. A
   changed, moved or removed entry that the last tag already had: stop and report it (ADR 0019).
4. **Bump.** Set `version` under `[workspace.package]` in `Cargo.toml`, then `cargo update --workspace --offline`.
   The diff of `Cargo.lock` holds only the `oh3-*` crates. `packaging/check-tag.sh v<version>` passes.
5. **Docs.** With a new migration: add the version's row to the table "Releases that migrate" in `docs/releasing.md`.
   Grep `docs/` for text that waits for this release ("next release", "the release after", "first release with") and
   name the version there. Nothing goes to `docs/todos/human-todos.md`: no push, tag, install or update steps.
6. **Gate.** `.claude/scripts/full-build.sh` in the background, after the last edit. Read its output in full; it must end
   with `full-build: OK`. A failure is fixed as its own commit before the release commits, then the gate runs again.
7. **Commit** on `master`: "Set the workspace version to <version>" (`Cargo.toml`, `Cargo.lock`), then the docs, if
   any, as a second commit. Never push, never tag. Remove what the release settles from the open-follow-ups memory note.
8. **Report** briefly: the gate's result, what is new since the last release in a few lines, and one line if the release
   migrates (older versions then refuse the database: copy the data folder and install on every Mac first). End with the
   commands, filled in:

   ```
   git push origin master
   git tag v<version> && git push origin v<version>
   ```

If the release run fails, nothing was published. Fix the cause (`ci-failure` skill), run the gate, commit, and give the
commands that move the tag: `git push origin master`, `git tag -f v<version>`, `git push -f origin v<version>`. Once the
GitHub Release exists, its tag never moves: the fix is a new patch version.
