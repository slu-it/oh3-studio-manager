#!/usr/bin/env bash
# check-docs-index.sh — checks that docs/index.md lists every doc and that its rows stay short.
#
# Usage:
#   check-docs-index.sh           check and print problems
#   check-docs-index.sh --hook    PostToolUse hook mode: reads the hook JSON on stdin and checks only when the
#                                 edited file is below docs/ of its repository (main tree or worktree); problems go
#                                 to stderr with exit 2 (shown to Claude)
#
# Checks: every docs/**/*.md (except index.md) is linked from docs/index.md; every link in the index points to an
# existing file; each row's summary is at most 120 characters; at most 12 comma-separated keywords.
#
# Exit codes: 0 ok (or hook input not about docs/), 1 problems found, 2 problems found in --hook mode.

set -u
# The caller's git location variables (a `git rebase -x` exec sets GIT_DIR) must not send git into another repository
# (this script does not source lib/common.sh, which unsets them).
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_PREFIX GIT_COMMON_DIR
root="$(cd "$(dirname "$0")/../.." && pwd)"

if [ "${1:-}" = "--hook" ]; then
  input="$(cat)"
  command -v jq >/dev/null 2>&1 || exit 0
  file="$(printf '%s' "$input" | jq -r '.tool_input.file_path // empty' 2>/dev/null)"
  [ -n "$file" ] || exit 0
  # The repository the edited file belongs to: the main tree or an agent's worktree.
  dir="$(dirname "$file")"
  [ -d "$dir" ] || exit 0
  root="$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null)" || exit 0
  case "$file" in
    "$root"/docs/*) ;;
    *) exit 0 ;;
  esac
fi
index="$root/docs/index.md"

problems=()

if [ ! -f "$index" ]; then
  problems+=("docs/index.md is missing")
else
  # Links in the index (relative to docs/).
  links="$(grep -oE '\]\([^)#]+\.md\)' "$index" | sed -E 's/^\]\((.*)\)$/\1/' | sort -u)"

  while IFS= read -r doc; do
    rel="${doc#"$root"/docs/}"
    [ "$rel" = "index.md" ] && continue
    if ! printf '%s\n' "$links" | grep -qxF "$rel"; then
      problems+=("not in docs/index.md: docs/$rel")
    fi
  done < <(find "$root/docs" -name '*.md' -type f | sort)

  while IFS= read -r link; do
    [ -z "$link" ] && continue
    [ -f "$root/docs/$link" ] || problems+=("index links to a missing file: docs/$link")
  done <<< "$links"

  # Row checks: | [title](path) | summary | keywords | related |
  while IFS= read -r row; do
    summary="$(printf '%s' "$row" | awk -F'|' '{print $3}' | sed -E 's/^ +| +$//g')"
    keywords="$(printf '%s' "$row" | awk -F'|' '{print $4}' | sed -E 's/^ +| +$//g')"
    title="$(printf '%s' "$row" | grep -oE '\]\([^)]+\)' | head -1)"
    if [ "${#summary}" -gt 120 ]; then
      problems+=("summary over 120 chars (${#summary}) in row $title")
    fi
    if [ -z "$summary" ]; then
      problems+=("empty summary in row $title")
    fi
    count="$(printf '%s' "$keywords" | awk -F',' '{print NF}')"
    if [ "${count:-0}" -gt 12 ]; then
      problems+=("more than 12 keywords ($count) in row $title")
    fi
  done < <(grep -E '^\| \[' "$index")
fi

if [ "${#problems[@]}" -eq 0 ]; then
  [ "${1:-}" = "--hook" ] || echo "docs index: OK"
  exit 0
fi

if [ "${1:-}" = "--hook" ]; then
  {
    echo "docs/index.md check failed — fix before continuing:"
    printf '  - %s\n' "${problems[@]}"
  } >&2
  exit 2
fi
echo "docs index: ${#problems[@]} problem(s)"
printf '  - %s\n' "${problems[@]}"
exit 1
