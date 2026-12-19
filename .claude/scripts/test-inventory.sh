#!/usr/bin/env bash
# test-inventory.sh — the set of tests of the workspace as a sorted multiset of test leaves, so a package that only
# moves code proves its tests unchanged: inventory before, move, `--compare` after.
#
# Usage:
#   test-inventory.sh [--from <nextest-list-file>] [--out <file>]
#   test-inventory.sh --compare <before-file> [--from <file>]
#
# The list: without --from, `cargo nextest list --workspace --run-ignored all --message-format oneline` from the
# repository root (the #[ignore]d window tests count too). Before it, the source file of every cargo target
# (src_path of each target in `cargo metadata --no-deps`, via touch_targets in lib/common.sh) is touched: worktrees
# share the target dir, and the list must come from this checkout's code, not from binaries another checkout built.
# A failed touch (cargo metadata fails, prints no metadata or lists no target) is exit 1 ("FAILED (cargo metadata)"),
# never a list without the touch; a failing run (e.g. a compile error) prints its output tail and exits 1, never an
# empty inventory. --from reads such a list from a file instead. Each line is "<binary id> <test path>"; an empty
# list is exit 1 too.
# The inventory: one line per test, sorted (LC_ALL=C), without binary id and module path, then "count=<n>". The key
# is the test's leaf: the last path segment; for an rstest case the fn segment before the first case_<n> joined with
# "::" to the rest (<fn>::case_1_x, or <fn>::case_1_x::<param>_1_<value> when it has #[values] too); for an rstest
# without cases, whose #[values] runs nextest names <fn>::<param>_<n>_<value> (one or more such segments at the end),
# the fn before them joined with the runs. The values-run form is the one check-red.sh uses
# (^[A-Za-z_][A-Za-z0-9_]*_[0-9]+(_|$)), and a segment counts as a run only when the list also has that
# param under the same path with n = 1 and with another n (rstest numbers its runs from 1): a plain test named like
# `the_window_opens_1200_by_800` stays a plain test, so moving it keeps its leaf (the lookup is per binary id).
# Duplicates stay: it is a multiset (`works` in several modules). Known blind spot: losing a test while adding another
# with the same leaf as one that exists several times (two `works` in different modules) shows as no difference;
# --compare prints each leaf present more than once now ("duplicate leaf: <name> ×<k>") and "duplicate leaves: <n>",
# so the reviewer of a move package checks those by hand.
# --out <file> writes the inventory there (stdout stays empty); otherwise it goes to stdout.
# --compare <before>: the inventory now against a file written earlier by this script (--out). Equal: last line
# "test-inventory: OK (<n> tests)". Otherwise one line per difference, "missing: <leaf> (<k> before, <j> now)" or
# "added: <leaf> (<k> before, <j> now)", then "test-inventory: FAILED (<m> missing, <a> added; <n0> before, <n1> now)".
# A test moved to another module keeps its leaf: equal.
# --from, --out and --compare paths are relative to the caller's directory. A --compare file whose last line is not
# "count=<n>" is no inventory: exit 3.
# Exit codes: 0 OK, 1 FAILED (differences, failing list, empty list), 3 usage error.

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
start_dir="$PWD"
cd "$ROOT" || exit 1

usage() { echo "test-inventory: $1"; echo "usage: test-inventory.sh [--from <list>] [--out <file>] | --compare <before> [--from <list>]"; exit 3; }

from="" out="" before=""
while [ $# -gt 0 ]; do
  case "$1" in
    --from) [ $# -ge 2 ] || usage "--from needs a file"; from="$2"; shift 2 ;;
    --out) [ $# -ge 2 ] || usage "--out needs a file"; out="$2"; shift 2 ;;
    --compare) [ $# -ge 2 ] || usage "--compare needs a file"; before="$2"; shift 2 ;;
    *) usage "unknown argument '$1'" ;;
  esac
done
abs() { case "$1" in /*|"") printf '%s' "$1" ;; *) printf '%s/%s' "$start_dir" "$1" ;; esac; }
from="$(abs "$from")" out="$(abs "$out")" before="$(abs "$before")"
[ -z "$before" ] || [ -z "$out" ] || usage "--compare and --out do not go together"
[ -z "$before" ] || [ -f "$before" ] || usage "no such file: $before"
[ -z "$before" ] || tail -n 1 "$before" | grep -qE '^count=[0-9]+$' || usage "not an inventory (no count=<n> last line): $before"
[ -z "$from" ] || [ -f "$from" ] || usage "no such file: $from"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

if [ -n "$from" ]; then
  cp "$from" "$tmp/list"
else
  if ! touch_targets "$ROOT" >"$tmp/err" 2>&1; then
    echo "test-inventory: touching the targets failed (cargo metadata)"
    tail -n 20 "$tmp/err"
    echo "test-inventory: FAILED (cargo metadata)"
    exit 1
  fi
fi
if [ -z "$from" ] && ! cargo nextest list --workspace --run-ignored all --message-format oneline >"$tmp/list" 2>"$tmp/err"; then
  echo "test-inventory: cargo nextest list failed"
  tail -n 20 "$tmp/err"
  tail -n 20 "$tmp/list"
  echo "test-inventory: FAILED (nextest list)"
  exit 1
fi

# leaves: <binary id> <test path> -> the leaf, sorted
awk '
  # A segment <param>_<n>_<value> is a values run only when the list holds that param under the same path with n = 1
  # and with another n (rstest numbers its runs from 1). Every "_<digits>" in the segment is a candidate for <n>, as
  # rstest names a destructured parameter __destruct_1_2__… (param __destruct_1, run 2).
  function register(prefix, s,   i, rest, d, key) {
    for (i = 1; i <= length(s); i++) {
      rest = substr(s, i)
      if (rest !~ /^_[0-9]+(_|$)/) continue
      match(rest, /^_[0-9]+/)
      d = substr(rest, 2, RLENGTH - 1) + 0
      key = prefix substr(s, 1, i - 1)
      if (!((key SUBSEP d) in seen)) { seen[key SUBSEP d] = 1; kinds[key]++ }
      if (d == 1) one[key] = 1
    }
  }
  function isvalues(j,   i, rest, key) {
    if (seg[j] !~ /^[A-Za-z_][A-Za-z0-9_]*_[0-9]+(_|$)/) return 0
    for (i = 1; i <= length(seg[j]); i++) {
      rest = substr(seg[j], i)
      if (rest !~ /^_[0-9]+(_|$)/) continue
      key = pre[j] substr(seg[j], 1, i - 1)
      if ((key in one) && kinds[key] >= 2) return 1
    }
    return 0
  }
  NF >= 2 {
    n = split($2, seg, "::")
    prefix = $1 "|"
    for (j = 1; j <= n; j++) { register(prefix, seg[j]); prefix = prefix seg[j] "::" }
    paths[++np] = $2
    bins[np] = $1
  }
  END {
    for (t = 1; t <= np; t++) {
      n = split(paths[t], seg, "::")
      pre[1] = bins[t] "|"
      for (j = 2; j <= n; j++) pre[j] = pre[j - 1] seg[j - 1] "::"
      start = n
      for (i = 2; i <= n; i++) if (seg[i] ~ /^case_[0-9]+/) { start = i - 1; break }
      if (start == n) {
        j = n
        while (j > 1 && isvalues(j)) j--
        if (j < n) start = j
      }
      leaf = seg[start]
      for (i = start + 1; i <= n; i++) leaf = leaf "::" seg[i]
      print leaf
    }
  }' "$tmp/list" | LC_ALL=C sort >"$tmp/leaves"
count="$(wc -l <"$tmp/leaves" | tr -d ' ')"
if [ "$count" -eq 0 ]; then
  echo "test-inventory: the test list is empty"
  echo "test-inventory: FAILED (no tests)"
  exit 1
fi
{ cat "$tmp/leaves"; echo "count=$count"; } >"$tmp/inventory"

if [ -z "$before" ]; then
  if [ -n "$out" ]; then cp "$tmp/inventory" "$out"; else cat "$tmp/inventory"; fi
  exit 0
fi

sed '$d' "$before" >"$tmp/before"
n0="$(wc -l <"$tmp/before" | tr -d ' ')"
LC_ALL=C awk -v n0="$n0" -v n1="$count" '
  FNR == NR { was[$0]++; next }
  { now[$0]++ }
  END {
    for (k in was) if (was[k] > now[k] + 0) { print k "\tmissing\t" was[k] "\t" now[k] + 0 }
    for (k in now) if (now[k] > was[k] + 0) { print k "\tadded\t" was[k] + 0 "\t" now[k] }
  }' "$tmp/before" "$tmp/leaves" | LC_ALL=C sort >"$tmp/diff"
uniq -cd "$tmp/leaves" | awk '{ c = $1; sub(/^ *[0-9]+ /, ""); print "duplicate leaf: " $0 " ×" c }' >"$tmp/dups"
dups="$(wc -l <"$tmp/dups" | tr -d ' ')"
if [ ! -s "$tmp/diff" ]; then
  cat "$tmp/dups"
  echo "duplicate leaves: $dups"
  echo "test-inventory: OK ($count tests)"
  exit 0
fi
missing=0 added=0
while IFS=$'\t' read -r leaf kind k j; do
  echo "$kind: $leaf ($k before, $j now)"
  if [ "$kind" = missing ]; then missing=$((missing + 1)); else added=$((added + 1)); fi
done <"$tmp/diff"
cat "$tmp/dups"
echo "duplicate leaves: $dups"
echo "test-inventory: FAILED ($missing missing, $added added; $n0 before, $count now)"
exit 1
