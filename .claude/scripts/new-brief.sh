#!/usr/bin/env bash
# new-brief.sh — writes the skeleton of a package brief and prints the agent prompt header to paste.
#
# Usage:
#   new-brief.sh <package> --display N --scratch <dir> [--force]
#
# Writes <dir>/<package>/brief.md: a title line, "Base commit:" (the output of git rev-parse master, never typed),
# "Display:", "Scratch folder:" (<dir>/<package>), then one heading per brief item 1-10 of the delegate skill
# ("The brief"), numbered as there, each with a one-line reminder of what goes there (items 8, red log form, and 9,
# base, display, scratch, say that the prompt header and the lines above hold them), and an unnumbered "Report"
# heading last. Prints "brief=<path>" and the prompt header: the role file to follow, the brief's path, the base
# commit with the reset command, the scratch folder, the display and the red-log rule (prove-red.sh --red,
# check-red.sh <base> --red; a package with only bash script tests skips check-red and writes its red log by hand).
# Refuses (exit 3): an existing brief (unless --force), displays 90-92 (the main session's, lib/common.sh), any display
# outside 93-99 (the range handed to agents; ADR 0006), a display the "Display:" line of another brief in <dir> already
# names, a display that is not a number, missing arguments.
# Exit codes: 0 OK, 3 usage error or refused.

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"

package=""
display=""
scratch=""
force=0
refuse() { echo "new-brief: refused: $1"; exit 3; }
while [ $# -gt 0 ]; do
  case "$1" in
    --display) shift; display="${1:-}" ;;
    --scratch) shift; scratch="${1:-}" ;;
    --force) force=1 ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    -*) refuse "unknown option $1" ;;
    *) package="$1" ;;
  esac
  shift
done
[ -n "$package" ] || refuse "usage: new-brief.sh <package> --display N --scratch <dir> [--force]"
[ -n "$display" ] || refuse "--display N is needed"
[ -n "$scratch" ] || refuse "--scratch <dir> is needed"
case "$display" in ''|*[!0-9]*) refuse "display '$display' is not a number" ;; esac
case "$display" in
  "$DISPLAY_VERIFY"|"$DISPLAY_RUN_APP"|"$DISPLAY_FULL_BUILD") refuse "display $display belongs to the main session (verify, run-app, full-build)" ;;
esac
case "$display" in 9[3-9]) ;; *) refuse "display $display is outside 93-99, the displays handed to agents (lib/common.sh)" ;; esac

folder="$scratch/$package"
brief="$folder/brief.md"
if [ -e "$brief" ] && [ "$force" -eq 0 ]; then refuse "$brief already exists (--force overwrites it)"; fi
for other in "$scratch"/*/brief.md; do
  [ -e "$other" ] || continue
  [ "$other" = "$brief" ] && continue
  if grep -Eq "^Display: $display( |\$)" "$other"; then refuse "display $display is already used by the brief of $(basename "$(dirname "$other")")"; fi
done

base="$(git -C "$ROOT" rev-parse master)"
mkdir -p "$folder"
cat >"$brief" <<MD
# $package: <title>

Base commit: $base
Display: $display
Scratch folder: $folder

## 1. Goal and acceptance criteria
Observable behaviour, one bullet per criterion.

## 2. Files
Files and types to touch; anything else needs a stop-and-report. Every claim about existing code is read there first.

## 3. New API
Signatures and behaviour of new API, incl. which thread it runs on; foreign tools as measured.

## 4. Tests and red first
Tests per behaviour and level; existing test files to extend (one near 500 lines: name the file to split into); the input on which only each guard decides; the failing-on-master test for a fix; hostile inputs.

## 5. Test targets
Beyond verify.sh --changed; whether the window-test mutation run is needed; verify.sh --ui when the window shows something elsewhere.

## 6. Docs to update
Grep docs/ for the name of every replaced API or command and list each hit.

## 7. Docs to read
The docs with their sections, so the agent skips the index.

## 8. Red log form
Held by the prompt header (and the lines above); write only exceptions here.

## 9. Base, display, scratch
Held by the prompt header (and the lines above); write only exceptions here.

## 10. Interactions
What the plan decided: which thread does what, who starts and stops background work, which package owns which migration.

## Report
Per implementer.md: commits, check-red.sh last line (Rust tests), verify.sh last line, mutation runs with their minutes= line, deviations, what needs a real-app look.
MD

echo "brief=$brief"
cat <<HEADER
--- prompt header ---
You are the implementer for package $package of OH3 Studio Manager. Read and follow \`.claude/agents/implementer.md\`, then the brief: $brief
Base commit: $base; only before your first commit: if \`git log -1\` is not $base, \`git reset --hard $base\`.
Your scratch folder: $folder. Display if you need one: $display.
Red log: $folder/red.txt: record each red with \`.claude/scripts/prove-red.sh --red $folder/red.txt …\`; before reporting run \`.claude/scripts/check-red.sh $base --red $folder/red.txt\` and give its last line. A package with only bash script tests skips check-red.sh and writes its red log by hand: \`<test file>: <case name><TAB><before-code|broken <path>:<line>><TAB><failure>\`, one line per new or changed case; the main session checks it with \`comm\`. A package with Rust and bash tests keeps its bash lines in a separate red file, which the main session checks with \`comm\`, not in the one given to check-red.sh.
HEADER
