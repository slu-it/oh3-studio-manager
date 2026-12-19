#!/usr/bin/env bash
# test-git-env.sh — the scripts that run git ignore the caller's git location variables (a `git rebase -x` exec sets
# GIT_DIR): each acts on its own repository although GIT_DIR points to another one (the decoy, whose history differs).
# One case per script that runs git and sources lib/common.sh (check-red, new-brief, cleanup-agent --round-end, verify
# --changed) and check-docs-index.sh (which runs git without it). merge-package has its own cases.
# shellcheck disable=SC2016,SC2119,SC2317  # helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

# fixture: $repo (the repository the script lives in) and $decoy (another one, with a commit $repo lacks)
fixture() {
  repo="$(cd "$(make_fixture_repo)" && pwd -P)"
  decoy="$(cd "$(make_fixture_repo)" && pwd -P)"
  git -C "$decoy" commit -q --allow-empty -m "decoy only"
  decoy_env="GIT_DIR=$decoy/.git"
}
in_decoy() { env "$decoy_env" "$@"; } # runs the command with GIT_DIR pointing to the decoy

# --- check-red.sh: the base commit and the new test are those of $repo
fixture
mkdir -p "$repo/crates/oh3-core/src"
printf 'pub fn prod() {}\n' >"$repo/crates/oh3-core/src/w.rs"
git -C "$repo" add -A
git -C "$repo" commit -q -m base
base="$(git -C "$repo" rev-parse HEAD)"
printf '#[test]\nfn fresh() {}\n' >>"$repo/crates/oh3-core/src/w.rs"
printf 'w::fresh\tbefore-code\tassertion failed\toh3-core\n' >"$WORK/red.txt"
expect_exit "check-red: GIT_DIR of another repository is ignored: exit 0" 0 in_decoy bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$WORK/red.txt"
expect_last "check-red: GIT_DIR of another repository is ignored: its new test is found" "check-red: OK (1 new tests, all red)"
expect_exit "check-red: GIT_OBJECT_DIRECTORY of another repository is ignored: exit 0" 0 env "GIT_OBJECT_DIRECTORY=$decoy/.git/objects" bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$WORK/red.txt"

# --- new-brief.sh: the base is master of $repo
fixture
git -C "$decoy" commit -q --allow-empty -m "decoy master moves"
in_decoy bash "$repo/.claude/scripts/new-brief.sh" P9 --display 96 --scratch "$WORK/scratch" >/dev/null 2>&1
if grep -qxF "Base commit: $(git -C "$repo" rev-parse master)" "$WORK/scratch/P9/brief.md"; then pass "new-brief: the base commit is the script's repository's master"; else fail "new-brief: the base commit is the script's repository's master" "$(grep '^Base commit' "$WORK/scratch/P9/brief.md")"; fi

# --- cleanup-agent.sh --round-end --dry-run: the worktrees are those of $repo
fixture
git -C "$repo" worktree add -q -b wt-merged "$repo/.claude/worktrees/merged" master
export CLEANUP_ALLOW_PIDS=0 # only the stand-ins' pids (none) may be touched
in_decoy bash "$repo/.claude/scripts/cleanup-agent.sh" --round-end --dry-run >"$WORK/out" 2>&1 </dev/null
expect_out "cleanup-agent: lists the worktree of its own repository" "would remove $repo/.claude/worktrees/merged (wt-merged)"
expect_last "cleanup-agent: dry run summary" "cleanup-agent: OK (1 would be removed, 0 kept, dry run)"

# --- verify.sh --changed: the changed package is found in $repo
fixture
fake_bin cargo <<'F'
#!/usr/bin/env bash
case "$1" in
  metadata) cat "$FAKE_METADATA"; exit 0 ;;
  nextest) [ "${2:-}" = "--version" ] && { echo "cargo-nextest 0.9.100"; exit 0; } ;;
esac
exit 0
F
export FAKE_METADATA="$WORK/metadata.json"
cat >"$FAKE_METADATA" <<J
{"packages":[{"name":"oh3-core","manifest_path":"$repo/crates/oh3-core/Cargo.toml","dependencies":[]}]}
J
# the same file is committed in the decoy (it sees no change), on a branch of $repo (changed against master)
mkdir -p "$repo/crates/oh3-core/src" "$decoy/crates/oh3-core/src"
echo x >"$decoy/crates/oh3-core/src/new.rs"
git -C "$decoy" add -A
git -C "$decoy" commit -q -m "same file"
git -C "$repo" checkout -q -b feat
echo x >"$repo/crates/oh3-core/src/new.rs"
git -C "$repo" add -A
git -C "$repo" commit -q -m "change a package"
in_decoy bash "$repo/.claude/scripts/verify.sh" --changed >"$WORK/out" 2>&1 </dev/null
if grep -qxF "packages: oh3-core" "$WORK/out"; then pass "verify: GIT_DIR of another repository is ignored: the changed package is found"; else fail "verify: GIT_DIR of another repository is ignored: the changed package is found" "$(head -c 300 "$WORK/out")"; fi

# --- check-docs-index.sh --hook: the edited file's repository is found
fixture
mkdir -p "$repo/docs"
echo "# Orphan" >"$repo/docs/orphan.md"
input="{\"tool_input\":{\"file_path\":\"$repo/docs/orphan.md\"}}"
expect_exit "check-docs-index hook: GIT_DIR of another repository is ignored: the orphan doc is reported (exit 2)" 2 in_decoy bash -c "printf '%s' '$input' | bash '$repo/.claude/scripts/check-docs-index.sh' --hook"

finish
