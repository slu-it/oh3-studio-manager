# shellcheck shell=bash
# common.sh — sourced by the scripts in .claude/scripts; not run on its own.
# Sets ROOT (repository root) and, inside the agent sandbox, a CARGO_TARGET_DIR of its own so Linux sandbox builds
# never clobber the user's macOS host builds in target/ (ADR 0002).

# The caller's git location variables (a `git rebase -x` exec sets GIT_DIR) must not send git into another
# repository: unset before anything runs git. Same set as tests/lib.sh.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_PREFIX GIT_COMMON_DIR

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
export ROOT
if [ -n "${SANDBOX_NAME:-}${SANDBOX_VM_ID:-}" ] && [ -z "${CARGO_TARGET_DIR:-}" ]; then
  export CARGO_TARGET_DIR="$ROOT/target/sandbox"
fi
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export TARGET_DIR
LOG_DIR="$TARGET_DIR/agent-logs"
mkdir -p "$LOG_DIR"
export LOG_DIR

# Display numbers (Xvfb): 90 verify --ui, 91 run-app, 92 full-build; 93–99 handed to agents in briefs.
DISPLAY_VERIFY=90
DISPLAY_RUN_APP=91
DISPLAY_FULL_BUILD=92
export DISPLAY_VERIFY DISPLAY_RUN_APP DISPLAY_FULL_BUILD

# Workspace member packages, one per line.
workspace_packages() {
  cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml" | jq -r '.packages[].name'
}

# Prints the given packages plus every workspace package that depends on them, transitively.
with_dependents() {
  local meta
  meta="$(cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml")"
  printf '%s\n' "$@" | jq -R -s --argjson meta "$meta" -r '
    (split("\n") | map(select(length > 0))) as $start
    | ($meta.packages | map({name, deps: [.dependencies[] | select(.path != null) | .name]})) as $pkgs
    | def closure($set):
        ($set + [$pkgs[] | select(any(.deps[]; . as $d | $set | index($d))) | .name] | unique) as $next
        | if ($next | length) == ($set | length) then $set else closure($next) end;
      closure($start | unique) | .[]'
}

# Workspace packages touched by changes against master (committed, staged, unstaged, untracked).
# A change to a root file (Cargo.toml, Cargo.lock, toolchain, .config/, .cargo/, locales/) selects every package.
changed_packages() {
  local base files
  base="$(git -C "$ROOT" merge-base master HEAD 2>/dev/null || echo HEAD)"
  files="$( { git -C "$ROOT" diff --name-only "$base"; git -C "$ROOT" ls-files --others --exclude-standard; } | sort -u)"
  if printf '%s\n' "$files" | grep -qE '^(Cargo\.toml|Cargo\.lock|rust-toolchain\.toml|clippy\.toml|\.config/|\.cargo/|locales/)'; then
    workspace_packages
    return
  fi
  cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml" \
    | jq -r --arg root "$ROOT/" '.packages[] | "\(.name)\t\(.manifest_path | ltrimstr($root) | sub("Cargo.toml$"; ""))"' \
    | while IFS=$'\t' read -r name dir; do
        if printf '%s\n' "$files" | grep -q "^$dir"; then echo "$name"; fi
      done
}

# touch_targets <checkout root>: touches the source file of every cargo target of the workspace there (the src_path of
# each target in `cargo metadata --no-deps`: src/main.rs, src/lib.rs, src/bin, tests, examples, custom `path =`), so
# a target dir shared between checkouts never serves a binary built from another checkout's code. The root may be
# relative or end in a slash: it is made absolute first, the form cargo's src_path has (built on the manifest path
# given, symlinks unresolved). Only files under the root are touched. Returns 1 when the root is no directory, when
# cargo metadata fails (cargo's own stderr goes to the caller's stderr), when its output is no metadata, or when no
# existing target file is under the root: callers stop then, never going on without the touch.
touch_targets() {
  local root meta paths p n=0
  root="$(CDPATH='' cd -- "$1" && pwd)" || return 1
  meta="$(cargo metadata --format-version 1 --no-deps --manifest-path "$root/Cargo.toml")" || return 1
  paths="$(printf '%s' "$meta" | jq -r '.packages[].targets[].src_path')" || return 1
  while IFS= read -r p; do
    case "$p" in "$root"/*) ;; *) continue ;; esac
    if [ -e "$p" ]; then touch "$p"; n=$((n + 1)); fi
  done <<<"$paths"
  if [ "$n" -eq 0 ]; then echo "cargo metadata lists no target in $root"; return 1; fi
}

# check_release_features: the release check of ADR 0022: the `test-support` feature must not be in oh3-app's normal
# feature graph (`cargo tree -p oh3-app -e features,normal`). Returns 0 clean, 1 when it leaks (the lines are
# printed), 2 when cargo tree itself fails.
check_release_features() {
  local tree leaks
  tree="$(cargo tree -p oh3-app -e features,normal --manifest-path "$ROOT/Cargo.toml" --locked 2>&1)" || { echo "release features: INCOMPLETE (cargo tree failed)"; printf '%s\n' "$tree" | head -10; return 2; }
  leaks="$(printf '%s\n' "$tree" | grep 'test-support')"
  if [ -n "$leaks" ]; then
    printf '%s\n' "$leaks"
    echo "release features: FAILED (test-support is in oh3-app's normal feature graph)"
    return 1
  fi
  echo "release features: OK (no test-support in oh3-app's normal graph)"
}
