#!/usr/bin/env bash
# test-new-brief.sh — tests new-brief.sh in a fixture repository (its master head is the expected base commit).
# shellcheck disable=SC2016,SC2119,SC2317  # backticks in expected text; helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

repo="$(cd "$(make_fixture_repo)" && pwd -P)"
base="$(git -C "$repo" rev-parse master)"
nb() { bash "$repo/.claude/scripts/new-brief.sh" "$@"; }
scratch="$WORK/scratch"
mkdir -p "$scratch"
brief="$scratch/P9/brief.md"

expect_exit "writes a brief: exit 0" 0 nb P9 --display 96 --scratch "$scratch"
expect_out "writes a brief: prints its path" "brief=$brief"
expect_same_line() { # <case> <line prefix> <wanted full line>: the first line starting with the prefix in the brief
  local got
  got="$(grep -m1 -F -- "$2" "$brief")"
  if [ "$got" = "$3" ]; then pass "$1"; else fail "$1" "got '$got', wanted '$3'"; fi
}
if [ "$(head -n 1 "$brief")" = "# P9: <title>" ]; then pass "brief: title line"; else fail "brief: title line" "got '$(head -n 1 "$brief")'"; fi
expect_same_line "brief: base commit is master's head" "Base commit:" "Base commit: $base"
expect_same_line "brief: display" "Display:" "Display: 96"
expect_same_line "brief: scratch folder" "Scratch folder:" "Scratch folder: $scratch/P9"
want="## 1. Goal and acceptance criteria
## 2. Files
## 3. New API
## 4. Tests and red first
## 5. Test targets
## 6. Docs to update
## 7. Docs to read
## 8. Red log form
## 9. Base, display, scratch
## 10. Interactions
## Report"
if [ "$(grep '^## ' "$brief")" = "$want" ]; then pass "brief: one heading per brief item, in order"; else fail "brief: one heading per brief item, in order" "got $(grep '^## ' "$brief" | tr '\n' ';')"; fi
# items 8 and 9 are held by the prompt header and the lines above the headings
for item in "8. Red log form" "9. Base, display, scratch"; do
  got="$(grep -A1 -F -- "## $item" "$brief" | tail -n 1)"
  if [ "$got" = "Held by the prompt header (and the lines above); write only exceptions here." ]; then pass "brief: item ${item%%.*} says the prompt header holds it"; else fail "brief: item ${item%%.*} says the prompt header holds it" "got '$got'"; fi
done
if grep -qF "check-red.sh last line (Rust tests)" "$brief"; then pass "brief: the Report heading asks for check-red's last line for Rust tests"; else fail "brief: the Report heading asks for check-red's last line for Rust tests" "$(tail -n 1 "$brief")"; fi
if [ "$(tail -n 2 "$brief" | head -n 1)" = "## Report" ]; then pass "brief: Report is the last heading, unnumbered"; else fail "brief: Report is the last heading, unnumbered" "got '$(tail -n 2 "$brief" | head -n 1)'"; fi
# every heading is followed by a one-line reminder and a blank line
bad="$(awk '/^## /{h=$0; getline r; getline b; if (r == "" || b != "") print h}' "$brief")"
if [ -z "$bad" ]; then pass "brief: every heading has a one-line reminder"; else fail "brief: every heading has a one-line reminder" "$bad"; fi
if grep -qF "anything else needs a stop-and-report" "$brief"; then pass "brief: reminder of the files item"; else fail "brief: reminder of the files item" "not in the brief"; fi

# the base is master, not the checked-out branch
git -C "$repo" checkout -q -b side
git -C "$repo" commit -q --allow-empty -m "side commit"
master_head="$(git -C "$repo" rev-parse master)"
expect_exit "base: brief written from another branch: exit 0" 0 nb P8 --display 97 --scratch "$scratch"
if grep -qxF "Base commit: $master_head" "$scratch/P8/brief.md"; then pass "base: master's head, not HEAD"; else fail "base: master's head, not HEAD" "$(grep '^Base commit' "$scratch/P8/brief.md")"; fi
git -C "$repo" checkout -q master

# the prompt header
expect_exit "header: exit 0" 0 nb P7 --display 98 --scratch "$scratch"
expect_out_has "header: names the role file" 'Read and follow `.claude/agents/implementer.md`'
expect_out_has "header: names the brief" "the brief: $scratch/P7/brief.md"
expect_out_has "header: names the reset command with the real base, only before a first commit" "only before your first commit: if \`git log -1\` is not $base, \`git reset --hard $base\`"
expect_out_lacks "header: no unconditional reset" "run \`git reset --hard"
expect_out_has "header: scratch folder" "Your scratch folder: $scratch/P7"
expect_out_has "header: display" "Display if you need one: 98"
expect_out_has "header: red log rule, recording" "record each red with \`.claude/scripts/prove-red.sh --red $scratch/P7/red.txt …\`"
expect_out_has "header: red log rule, check" "before reporting run \`.claude/scripts/check-red.sh $base --red $scratch/P7/red.txt\` and give its last line"
expect_out_has "header: red log rule, bash-only packages skip check-red" "A package with only bash script tests skips check-red.sh and writes its red log by hand"
expect_out_has "header: red log rule, a package with Rust and bash tests keeps the bash lines apart" "A package with Rust and bash tests keeps its bash lines in a separate red file, which the main session checks with \`comm\`"
expect_out_has "header: red log rule, the hand-written form and its check" "\`<test file>: <case name><TAB><before-code|broken <path>:<line>><TAB><failure>\`, one line per new or changed case; the main session checks it with \`comm\`"

# refusals
before="$(cat "$brief")"
expect_exit "refuses an existing brief: exit 3" 3 nb P9 --display 99 --scratch "$scratch"
expect_out_has "refuses an existing brief: says why" "already exists"
if [ "$(cat "$brief")" = "$before" ]; then pass "refuses an existing brief: file untouched"; else fail "refuses an existing brief: file untouched" "changed"; fi
expect_exit "--force overwrites the brief: exit 0" 0 nb P9 --display 99 --scratch "$scratch" --force
expect_same_line "--force overwrites the brief: new display" "Display:" "Display: 99"
expect_exit "--force keeps the package's own display free: exit 0" 0 nb P9 --display 99 --scratch "$scratch" --force
expect_exit "refuses display 90: exit 3" 3 nb P1 --display 90 --scratch "$scratch"
expect_exit "refuses display 91: exit 3" 3 nb P1 --display 91 --scratch "$scratch"
expect_exit "refuses display 92: exit 3" 3 nb P1 --display 92 --scratch "$scratch"
expect_out_has "refuses display 92: says why" "main session"
if [ -e "$scratch/P1/brief.md" ]; then fail "refusals write nothing" "brief exists"; else pass "refusals write nothing"; fi
expect_exit "refuses a display another brief uses: exit 3" 3 nb P1 --display 99 --scratch "$scratch"
expect_out_has "refuses a display another brief uses: names that package" "P9"
mkdir -p "$scratch/P6"
printf '# P6: x\n\nBase commit: x\nDisplay: 94 (shared with the mutation run)\n' >"$scratch/P6/brief.md"
expect_exit "refuses a display another brief uses with a note after the number: exit 3" 3 nb P5 --display 94 --scratch "$scratch"
expect_out_has "refuses a display another brief uses with a note after the number: names that package" "P6"
printf '# P6: x\n\nBase commit: x\nDisplay: 940\n' >"$scratch/P6/brief.md"
expect_exit "a display that only starts with the same digits is free: exit 0" 0 nb P5 --display 94 --scratch "$scratch"
expect_exit "a display unused by the other briefs: exit 0" 0 nb P1 --display 95 --scratch "$scratch"
# the agents' range is 93-99: a fresh scratch folder, so no other refusal can be the reason
range_scratch="$WORK/range"
mkdir -p "$range_scratch"
expect_exit "refuses display 100: exit 3" 3 nb PA --display 100 --scratch "$range_scratch"
expect_out_has "refuses display 100: names the agents' range" "93-99"
expect_exit "refuses display 9: exit 3" 3 nb PB --display 9 --scratch "$range_scratch"
expect_out_has "refuses display 9: names the agents' range" "93-99"
expect_exit "refuses display 89: exit 3" 3 nb PC --display 89 --scratch "$range_scratch"
expect_exit "accepts display 93, the lowest agent display: exit 0" 0 nb PD --display 93 --scratch "$range_scratch"
expect_exit "accepts display 99, the highest agent display: exit 0" 0 nb PS --display 99 --scratch "$range_scratch"
expect_exit "refuses a display that is not a number: exit 3" 3 nb P2 --display 9x --scratch "$scratch"
expect_exit "refuses a missing display: exit 3" 3 nb P2 --scratch "$scratch"
expect_out_has "refuses a missing display: says so" "--display N is needed"
expect_exit "refuses a missing scratch folder: exit 3" 3 nb P2 --display 94
expect_exit "refuses a missing package: exit 3" 3 nb --display 94 --scratch "$scratch"
expect_exit "refuses an unknown option: exit 3" 3 nb P2 --display 94 --scratch "$scratch" --bogus
expect_exit "help: exit 0" 0 nb --help
expect_out "help: prints the usage line" "#   new-brief.sh <package> --display N --scratch <dir> [--force]"
expect_out_lacks "help: stops at the header" "set -u"

finish
