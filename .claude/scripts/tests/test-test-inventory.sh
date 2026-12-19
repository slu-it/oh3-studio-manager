#!/usr/bin/env bash
# test-test-inventory.sh — tests test-inventory.sh with a fake cargo that prints a canned `nextest list`.
# shellcheck disable=SC2119
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
mkdir -p "$FAKE"
export FAKE
fake_bin cargo <<'F'
#!/usr/bin/env bash
echo "$*" >>"$FAKE/cargo.log"
if [ "$1" = metadata ]; then
  # canned `cargo metadata --no-deps`: one package whose targets are every .rs file of the fixture's crates
  # (a real one lists each target's src_path the same way: absolute, also for a relative or slash-ended manifest path)
  manifest=""
  while [ $# -gt 0 ]; do [ "$1" = --manifest-path ] && manifest="$2"; shift; done
  dir="$(cd "$(dirname "$manifest")" 2>/dev/null && pwd)" || { echo "error: manifest path \`$manifest\` does not exist" >&2; exit 101; }
  if [ -f "$FAKE/metadata-fails" ]; then echo 'error: failed to parse manifest' >&2; exit 101; fi
  if [ -f "$FAKE/metadata-empty" ]; then echo '{"packages":[{"targets":[]}]}'; exit 0; fi
  # cargo succeeds and still warns on stderr (e.g. a member's [profile.release]): stdout stays pure JSON
  if [ -f "$FAKE/metadata-warns" ]; then echo 'warning: profiles for the non root package will be ignored' >&2; fi
  # plus the path in $FAKE/outside when it exists: a target outside the checkout, which must never be touched
  # ($FAKE/metadata-outside-only: that one alone)
  { [ -f "$FAKE/metadata-outside-only" ] || find "$dir/crates" -name '*.rs'; if [ -f "$FAKE/outside" ]; then cat "$FAKE/outside"; fi; } | jq -R -s '{packages: [{targets: (split("\n") | map(select(length > 0)) | map({src_path: .}))}]}'
  exit 0
fi
# every target source must be newer than the fixture's stale stamp (2000-01-01): the list must not come from old binaries
find crates -name '*.rs' -print0 | while IFS= read -r -d '' f; do
  [ -n "$(find "$f" -newermt 2001-01-01)" ] || echo "stale $f" >>"$FAKE/stale.log"
done
if [ -f "$FAKE/cargo-fails" ]; then
  echo 'error[E0425]: cannot find value `nothing` in this scope'
  exit 101
fi
cat "$FAKE/list"
F

repo="$(make_fixture_repo)"
script="$repo/.claude/scripts/test-inventory.sh"
mkdir -p "$repo/crates/a/src" "$repo/crates/b/src" "$repo/crates/b/tests" "$repo/crates/c/examples/demo" "$repo/crates/a/src/bin"
# a target at a non-standard path with a space (a custom `path =`): only cargo metadata names it, and as one path
mkdir -p "$repo/crates/c/odd dir"
for f in crates/a/src/main.rs crates/b/src/lib.rs crates/b/tests/t.rs crates/c/examples/demo/main.rs crates/a/src/bin/tool.rs crates/c/examples/single.rs "crates/c/odd dir/entry.rs"; do
  echo '// fixture' >"$repo/$f"
  touch -d 2000-01-01 "$repo/$f"
done
ti() { bash "$script" "$@"; }
# outside the checkout, in a sibling whose name starts with the checkout's: a prefix match without the slash takes it
outside="${repo}2/crates/x.rs"
mkdir -p "$(dirname "$outside")"
echo '// outside the checkout' >"$outside"
touch -d 2000-01-01 "$outside"
echo "$outside" >"$FAKE/outside"
# stale_fixture: every fixture target source gets the old stamp again; stale_files: those that still have it.
stale_fixture() { find "$repo/crates" -name '*.rs' -exec touch -d 2000-01-01 {} +; }
stale_files() { find "$repo/crates" -name '*.rs' ! -newermt 2001-01-01; }

BIN='oh3-app::bin/oh3-studio-manager'
cat >"$FAKE/list" <<EOF
$BIN app::zeta::tests::plain_one
$BIN app::alpha::tests::works
$BIN app::beta::tests::works
$BIN app::booking_entries::tests::around_every_entry_once::case_1_by_start_then_id
$BIN app::booking_entries::tests::around_every_entry_once::case_2_other
oh3-app::window_calendar painted_in_colour::case_1_dark
$BIN calendar::tests::look::no_icon::case_1_on_its_own::mode_1_CalendarMode__Week
$BIN calendar::tests::look::no_icon::case_1_on_its_own::mode_2_CalendarMode__Month
$BIN app::customer_tests::enter_opens::button_1___Löschen__::bookings_1_0
$BIN app::customer_tests::enter_opens::button_1___Löschen__::bookings_2_1
$BIN app::customer_tests::enter_opens::button_2___Anna__::bookings_1_0
$BIN app::values_tests::a_values_test::mode_1_Week
$BIN app::values_tests::a_values_test::mode_2_Month
$BIN app::windows::the_window_opens_1200_by_800
oh3-core::lib root_fn
$BIN app::d::tests::destr::__destruct_1_1__A
$BIN app::d::tests::destr::__destruct_1_2__B
$BIN app::s::tests::single::mode_1_x
$BIN app::sz::tests::size_800_a
$BIN app::sz::tests::size_1200_b
oh3-app::bin/first m::fw::level_1_a
oh3-app::bin/second m::fw::level_2_b
EOF

expect_exit "list from a file: exit 0" 0 ti --from "$FAKE/list"
expect_out "plain test: its leaf only" "plain_one"
expect_out "plain test in a window binary: its leaf" "painted_in_colour::case_1_dark"
expect_out "rstest case: fn::case" "around_every_entry_once::case_1_by_start_then_id"
expect_out "rstest second case" "around_every_entry_once::case_2_other"
expect_out "case with values: fn and everything after" "no_icon::case_1_on_its_own::mode_1_CalendarMode__Week"
expect_out "case with values: second run" "no_icon::case_1_on_its_own::mode_2_CalendarMode__Month"
expect_out "values run with two parameters: fn::runs" "enter_opens::button_1___Löschen__::bookings_1_0"
expect_out "values run with one parameter: fn::run" "a_values_test::mode_2_Month"
expect_out "no module path: a root fn" "root_fn"
expect_out "destructured parameters: fn::param" "destr::__destruct_1_1__A"
expect_out "destructured parameters: second run" "destr::__destruct_1_2__B"
expect_out "a single #[values] run is a plain test" "mode_1_x"
expect_out "plain siblings without an n=1 run stay plain: first" "size_800_a"
expect_out "plain siblings without an n=1 run stay plain: second" "size_1200_b"
expect_out "runs in another binary do not make a run: first binary" "level_1_a"
expect_out "runs in another binary do not make a run: second binary" "level_2_b"
expect_out "a plain test named like a values run (no sibling run 1): its leaf only" "the_window_opens_1200_by_800"
expect_out_lacks "no binary id" "oh3-app"
expect_out_lacks "no module path" "tests::"
expect_last "the last line is the count" "count=22"

ti --from "$FAKE/list" >"$WORK/inv.txt"
if [ "$(grep -c '^works$' "$WORK/inv.txt")" -eq 2 ]; then pass "duplicates stay"; else fail "duplicates stay" "$(cat "$WORK/inv.txt")"; fi
if [ "$(sed '$d' "$WORK/inv.txt")" = "$(sed '$d' "$WORK/inv.txt" | LC_ALL=C sort)" ]; then pass "sorted bytewise"; else fail "sorted bytewise" "$(cat "$WORK/inv.txt")"; fi
if [ "$(sed -n 1p "$WORK/inv.txt")" = "a_values_test::mode_1_Week" ]; then pass "sorted: first line"; else fail "sorted: first line" "$(head -3 "$WORK/inv.txt")"; fi

expect_exit "--out writes the file" 0 ti --from "$FAKE/list" --out "$WORK/o.txt"
if cmp -s "$WORK/o.txt" "$WORK/inv.txt"; then pass "--out: file equals the stdout form"; else fail "--out: file equals the stdout form" "differs"; fi
expect_out_lacks "--out: the inventory is not on stdout" "plain_one"

# without --from it runs cargo nextest list
rm -f "$FAKE/cargo.log" "$FAKE/stale.log"
expect_exit "without --from: runs cargo" 0 ti
if [ ! -e "$FAKE/stale.log" ]; then pass "without --from: every crate root is touched before cargo runs"; else fail "without --from: every crate root is touched before cargo runs" "$(cat "$FAKE/stale.log")"; fi
expect_last "without --from: count" "count=22"
if [ -n "$(find "$repo/crates/c/odd dir/entry.rs" -newermt 2001-01-01)" ]; then pass "without --from: a target at a non-standard path with a space is touched"; else fail "without --from: a target at a non-standard path with a space is touched" "stale"; fi
if [ -z "$(find "$outside" -newermt 2001-01-01)" ]; then pass "without --from: a target outside the checkout keeps its mtime"; else fail "without --from: a target outside the checkout keeps its mtime" "touched"; fi
if grep -qxF 'nextest list --workspace --run-ignored all --message-format oneline' "$FAKE/cargo.log"; then pass "cargo is asked for the ignored tests too"; else fail "cargo is asked for the ignored tests too" "$(cat "$FAKE/cargo.log")"; fi

# cargo metadata succeeds with a warning on stderr: the warning is no part of the JSON, the targets are touched
stale_fixture
touch "$FAKE/metadata-warns"
expect_exit "cargo metadata with a warning: exit 0" 0 ti
if [ -z "$(stale_files)" ]; then pass "cargo metadata with a warning: the targets are touched"; else fail "cargo metadata with a warning: the targets are touched" "$(stale_files)"; fi
rm -f "$FAKE/metadata-warns"

# touch_targets itself, with the root in another form than cargo's absolute src_path: never a silent no-op
# shellcheck disable=SC2317 source=../lib/common.sh  # tt_in is called through expect_exit
tt_in() { (cd "$1" && source "$repo/.claude/scripts/lib/common.sh" && touch_targets "$2"); } # <cwd> <root>
stale_fixture
expect_exit "touch_targets with a trailing slash on the root: exit 0" 0 tt_in "$WORK" "$repo/"
if [ -z "$(stale_files)" ]; then pass "touch_targets with a trailing slash on the root: the targets are touched"; else fail "touch_targets with a trailing slash on the root: the targets are touched" "$(stale_files)"; fi
stale_fixture
expect_exit "touch_targets with a relative root: exit 0" 0 tt_in "$(dirname "$repo")" "$(basename "$repo")"
if [ -z "$(stale_files)" ]; then pass "touch_targets with a relative root: the targets are touched"; else fail "touch_targets with a relative root: the targets are touched" "$(stale_files)"; fi
expect_exit "touch_targets with a root that does not exist: exit 1" 1 tt_in "$WORK" "$WORK/no-such-root"

# cargo metadata lists targets, but none under the root: nothing was touched, so no list
touch "$FAKE/metadata-outside-only"
rm -f "$FAKE/cargo.log"
expect_exit "no target under the root: exit 1" 1 ti
expect_out_has "no target under the root: says so" "cargo metadata lists no target in $repo"
if ! grep -q nextest "$FAKE/cargo.log" 2>/dev/null; then pass "no target under the root: nextest never ran"; else fail "no target under the root: nextest never ran" "$(cat "$FAKE/cargo.log")"; fi
rm -f "$FAKE/metadata-outside-only"

touch "$FAKE/metadata-fails"
rm -f "$FAKE/cargo.log"
expect_exit "failing cargo metadata: exit 1" 1 ti
expect_out "failing cargo metadata: says so" "test-inventory: touching the targets failed (cargo metadata)"
expect_out_has "failing cargo metadata: cargo's own error is shown" "error: failed to parse manifest"
expect_out_lacks "failing cargo metadata: no inventory" "count="
if ! grep -q nextest "$FAKE/cargo.log" 2>/dev/null; then pass "failing cargo metadata: nextest never ran"; else fail "failing cargo metadata: nextest never ran" "$(cat "$FAKE/cargo.log")"; fi
rm -f "$FAKE/metadata-fails"

# cargo metadata lists no target: nothing was touched, so no list
touch "$FAKE/metadata-empty"
rm -f "$FAKE/cargo.log"
expect_exit "cargo metadata without targets: exit 1" 1 ti
expect_out_has "cargo metadata without targets: says so" "cargo metadata lists no target"
if ! grep -q nextest "$FAKE/cargo.log" 2>/dev/null; then pass "cargo metadata without targets: nextest never ran"; else fail "cargo metadata without targets: nextest never ran" "$(cat "$FAKE/cargo.log")"; fi
rm -f "$FAKE/metadata-empty"

touch "$FAKE/cargo-fails"
expect_exit "failing nextest list: exit 1" 1 ti
expect_out_has "failing nextest list: output tail" "cannot find value"
expect_out_lacks "failing nextest list: no tail headers" "==>"
expect_out_lacks "failing nextest list: no inventory" "count="
rm -f "$WORK/o2.txt"
expect_exit "failing nextest list with --out: exit 1" 1 ti --out "$WORK/o2.txt"
if [ ! -e "$WORK/o2.txt" ]; then pass "failing nextest list: no file written"; else fail "failing nextest list: no file written" "exists"; fi
rm -f "$FAKE/cargo-fails"

# --- compare
cp "$WORK/inv.txt" "$WORK/before.txt"
expect_exit "compare equal: exit 0" 0 ti --compare "$WORK/before.txt" --from "$FAKE/list"
expect_last "compare equal: last line" "test-inventory: OK (22 tests)"

# a test moved to another module: same leaf, equal
sed 's/app::alpha::tests::works/app::gamma::tests::works/' "$FAKE/list" >"$FAKE/moved"
expect_exit "compare moved test: exit 0" 0 ti --compare "$WORK/before.txt" --from "$FAKE/moved"
expect_last "compare moved test: OK" "test-inventory: OK (22 tests)"

# missing and added
grep -v 'plain_one' "$FAKE/list" >"$FAKE/less"
expect_exit "compare missing: exit 1" 1 ti --compare "$WORK/before.txt" --from "$FAKE/less"
expect_out "compare missing: the line" "missing: plain_one (1 before, 0 now)"
expect_last "compare missing: last line" "test-inventory: FAILED (1 missing, 0 added; 22 before, 21 now)"

{ cat "$FAKE/list"; echo "$BIN app::new::tests::fresh"; } >"$FAKE/more"
expect_exit "compare added: exit 1" 1 ti --compare "$WORK/before.txt" --from "$FAKE/more"
expect_out "compare added: the line" "added: fresh (0 before, 1 now)"
expect_last "compare added: last line" "test-inventory: FAILED (0 missing, 1 added; 22 before, 23 now)"

# a duplicate lost: counted
grep -v 'app::beta::tests::works' "$FAKE/list" >"$FAKE/dup"
expect_exit "compare lost duplicate: exit 1" 1 ti --compare "$WORK/before.txt" --from "$FAKE/dup"
expect_out "compare lost duplicate: counts" "missing: works (2 before, 1 now)"

# compare through cargo
expect_exit "compare without --from: runs cargo" 0 ti --compare "$WORK/before.txt"
touch "$FAKE/cargo-fails"
expect_exit "compare with failing nextest list: exit 1" 1 ti --compare "$WORK/before.txt"
expect_out_has "compare with failing nextest list: output tail" "cannot find value"
expect_out_lacks "compare with failing nextest list: not reported as missing tests" "missing:"
rm -f "$FAKE/cargo-fails"

# paths are the caller's, not the repository root's: each of the three is shown by its own case
mkdir -p "$WORK/elsewhere"
cp "$FAKE/list" "$WORK/elsewhere/list"
(cd "$WORK/elsewhere" && bash "$script" --from list --out "$WORK/rel-from.txt") >"$WORK/out" 2>&1
if cmp -s "$WORK/rel-from.txt" "$WORK/inv.txt"; then pass "relative --from is the caller's"; else fail "relative --from is the caller's" "$(head -c 200 "$WORK/out")"; fi
(cd "$WORK/elsewhere" && bash "$script" --from "$FAKE/list" --out rel-out.txt) >"$WORK/out" 2>&1
if cmp -s "$WORK/elsewhere/rel-out.txt" "$WORK/inv.txt"; then pass "relative --out is the caller's"; else fail "relative --out is the caller's" "$(head -c 200 "$WORK/out")"; fi
cp "$WORK/inv.txt" "$WORK/elsewhere/rel-before.txt"
(cd "$WORK/elsewhere" && bash "$script" --from "$FAKE/list" --compare rel-before.txt) >"$WORK/out" 2>&1
expect_last "relative --compare is the caller's" "test-inventory: OK (22 tests)"

# duplicates are information: a lost test hidden by an added one with the same leaf is not seen otherwise
ti --compare "$WORK/before.txt" --from "$FAKE/list" >"$WORK/out" 2>&1
expect_out "compare equal: duplicate leaves line" "duplicate leaves: 1"
expect_out "compare equal: the duplicate leaf itself" "duplicate leaf: works ×2"
ti --compare "$WORK/before.txt" --from "$FAKE/less" >"$WORK/out" 2>&1
expect_out "compare differing: duplicate leaves line" "duplicate leaves: 1"
expect_out "compare differing: the duplicate leaf itself" "duplicate leaf: works ×2"

# a before file that is no inventory
printf 'works\nworks\n' >"$WORK/notinv.txt"
expect_exit "usage: before file without count line" 3 ti --compare "$WORK/notinv.txt" --from "$FAKE/list"

# --- usage
expect_exit "usage: unknown option" 3 ti --bogus
expect_exit "usage: --from without value" 3 ti --from
expect_exit "usage: --out without value" 3 ti --out
expect_exit "usage: --compare without value" 3 ti --compare
expect_exit "usage: --compare file missing" 3 ti --compare "$WORK/nope.txt" --from "$FAKE/list"
expect_exit "usage: --from file missing" 3 ti --from "$WORK/nope.txt"
expect_exit "usage: --compare with --out" 3 ti --compare "$WORK/before.txt" --out "$WORK/x.txt" --from "$FAKE/list"
expect_exit "usage: stray argument" 3 ti stray
: >"$FAKE/empty"
expect_exit "an empty list is no inventory: exit 1" 1 ti --from "$FAKE/empty"

finish
