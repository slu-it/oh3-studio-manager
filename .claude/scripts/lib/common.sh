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
# A change to a root file (Cargo.toml, Cargo.lock, toolchain, .config/) selects every package.
changed_packages() {
  local base files
  base="$(git -C "$ROOT" merge-base master HEAD 2>/dev/null || echo HEAD)"
  files="$( { git -C "$ROOT" diff --name-only "$base"; git -C "$ROOT" ls-files --others --exclude-standard; } | sort -u)"
  if printf '%s\n' "$files" | grep -qE '^(Cargo\.toml|Cargo\.lock|rust-toolchain\.toml|clippy\.toml|\.config/)'; then
    workspace_packages
    return
  fi
  cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml" \
    | jq -r --arg root "$ROOT/" '.packages[] | "\(.name)\t\(.manifest_path | ltrimstr($root) | sub("Cargo.toml$"; ""))"' \
    | while IFS=$'\t' read -r name dir; do
        if printf '%s\n' "$files" | grep -q "^$dir"; then echo "$name"; fi
      done
}
