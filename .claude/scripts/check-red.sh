#!/usr/bin/env bash
# check-red.sh — checks that every new test of a diff has its red line in the red log written by prove-red.sh.
#
# Usage:
#   check-red.sh <base> --red <file>
#
# New tests: functions of the diff against <base> (committed, staged, unstaged, untracked *.rs files) that have
# #[test], #[rstest] or #[tokio::test] among the attribute lines directly above them (attributes may span lines;
# blank lines, comments and other attributes may sit between) and whose module path + name is absent from <base>.
# The module path is derived from the file (src/a/b.rs -> a::b, a/mod.rs -> a, src/x/tests/a.rs -> x::tests::a,
# lib.rs/main.rs and the integration tests crates/<c>/tests/*.rs -> none; a file named by `#[path = "f.rs"] mod x;`
# -> the declaring file's path::x) plus inline `mod x { … }` nesting, so two tests of the same name in different
# modules or files are different tests. A renamed file (git's rename detection against <base>) is compared with its
# source by name only; a test moved between two existing files counts as new there (and at its old place nothing is
# required).
# An rstest case counts as one test: a new fn needs a red line per #[case]; for an old one, the #[case…] attribute
# texts at <base> and now are compared as a multiset and each text that is new (added, edited or moved: fails safe)
# needs a line for its position now, case_<n> (n compared as a number: rstest writes case_01 from 10 cases on). The
# runs of one case under #[values] (<fn>::case_1_x::<param>_1_…, …_2_…) count as that case once. An rstest without
# #[case] (e.g. #[values]) needs one line per fn (nextest names its runs <fn>::<param>_<n>_…), not one per value
# combination.
# A red line counts for a test only by the test's full key (<module path>::<fn>, "<fn>" at a crate root): its first
# field is the key (plain test), starts with "<key>::case_<n>" (case), or is the key or a run "<key>::<p>_<n>_…" of
# it (#[values]/fixtures-only rstest; a test in a module named like the fn is none), and its binary id (4th field)
# is one the test runs in: package = the crate's [package] name (crates/<c>/Cargo.toml, else <c>), binary = <stem>
# for crates/<c>/tests/<stem>.rs, "example/<name>" for crates/<c>/examples/<name>.rs and <name>/…, the lib or a bin
# target (<pkg>, <pkg>::bin/<name>) for src/ (a crate with both lib.rs and main.rs is not told apart; none has both).
# A line without a binary id counts for nothing.
# Red line form (prove-red.sh): "<test path>\t<before-code | broken <path>:<line>>\t<panic message>\t<binary id>".
# Only lines whose second field is "before-code" or "broken <path>:<line>" count; other non-blank lines are reported
# as "not written by prove-red: <line>" and fail the check. A missing red file counts as empty; a relative --red path
# is relative to the caller's directory.
# A test under #[cfg(target_os = "<os>")] of another OS than this machine's (on the fn or on a `mod x {` around it)
# cannot be shown red here: it is listed as "not runnable here: <file>:<line> <fn> (cfg target_os)" (for the report)
# and neither counted nor missing.
# Prints "missing: <file>:<line> <fn>" / "missing case: <file>:<line> <fn> (<k> of <n> cases red): case_<n>, …"
# per gap.
# The first line is "checkout=<root>": the checkout whose diff is checked (the script's own checkout, not the caller's
# directory: run the copy in the worktree that holds the tests). When the diff has no new test, each valid red line's
# fn (its last path segment; the fn before case_<n> or a #[values] run for rstest lines) must be a `fn <name>` in a
# changed .rs file of the checkout (committed, uncommitted or untracked), as for a fix extending an old test; else the
# red log belongs to another checkout: FAILED ("the red log has <n> lines but <root> has no new tests against
# <base>, and no changed .rs file there has the fn of <k> of them (<fn>, ...)", "(empty)" for a line without a
# name; then "no .rs change here: a bash-only package skips check-red; else run the copy …" when the checkout has
# no .rs change at all). An old test strengthened only through a helper or a table in another file fails this rule
# (its own file is unchanged): touch the test, or tell the main session. A package with Rust and bash tests and no
# new Rust test keeps its bash lines in a separate red file, not in the one given to check-red.
# A whitespace-only line counts as blank. A valid red line matching no new test is listed as
# "unmatched red: <test path>" (information only: a test can be renamed after its red proof, or extended).
# Last line: "check-red: OK (<n> new tests, all red)" or "check-red: FAILED (<m> missing)"
# (with "<b> not written by prove-red" when only such lines are the trouble).
# Exit codes: 0 OK, 1 FAILED, 3 usage error.

set -u
start_dir="$PWD"
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

base=""
red_file=""
while [ $# -gt 0 ]; do
  case "$1" in
    --red) shift; red_file="${1:-}" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    -*) echo "check-red: unknown option $1"; exit 3 ;;
    *) base="$1" ;;
  esac
  shift
done
echo "checkout=$ROOT"
if [ -z "$base" ] || [ -z "$red_file" ]; then echo "check-red: usage: check-red.sh <base> --red <file>"; exit 3; fi
case "$red_file" in /*) ;; *) red_file="$start_dir/$red_file" ;; esac
git rev-parse --verify -q "$base^{commit}" >/dev/null || { echo "check-red: unknown commit $base"; exit 3; }

# Rust's target_os of this machine: a test under #[cfg(target_os = "<other>")] cannot run (nor be shown red) here
host_os="$(uname -s | tr '[:upper:]' '[:lower:]')"
[ "$host_os" = darwin ] && host_os=macos

# tests_of: reads a Rust source on stdin, prints "<inline module path>|<fn>|<line>|<cases>|<values-only>|<other os>|
# <case texts>" per test function (case texts: each #[case…] attribute, lines trimmed and joined by a space, separated
# by \036; last, as they may hold "|"). Attributes are tracked to their closing bracket; modules by brace depth.
tests_of() {
  awk -v host="$host_os" '
    function reset() { is_test = 0; is_rstest = 0; cases = 0; other_os = 0; ctexts = "" }
    function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
    function add_case(s) { cases++; ctexts = ctexts (ctexts == "" ? "" : "\036") s }
    function count(s, ch,   n, i) { n = 0; for (i = 1; i <= length(s); i++) if (substr(s, i, 1) == ch) n++; return n }
    function code(s,   t) { t = s; gsub(/"([^"\\]|\\.)*"/, "", t); gsub(chr, "", t); sub(/\/\/.*/, "", t); return t }
    function modpath(   i, p) { p = ""; for (i = 1; i <= nmod; i++) p = p (i > 1 ? "::" : "") modname[i]; return p }
    BEGIN { q = sprintf("%c", 39); chr = q "[^" q "]" q; depth = 0; nmod = 0; in_attr = 0; reset() }
    {
      line = $0
      if (in_attr) {
        t = code(line); adepth += count(t, "[") - count(t, "]")
        if (attr_case) ctext = ctext " " trim(line)
        if (adepth <= 0) { in_attr = 0; if (attr_case) add_case(ctext) }
        next
      }
      if (line ~ /^[ \t]*#\[/) {
        t = code(line)
        attr_case = 0
        if (line ~ /^[ \t]*#\[(test|rstest|tokio::test)([^A-Za-z0-9_]|$)/) { is_test = 1; if (line ~ /^[ \t]*#\[rstest/) is_rstest = 1 }
        else if (line ~ /^[ \t]*#\[case[(:]/) { attr_case = 1; ctext = trim(line) }
        else if (line ~ /^[ \t]*#\[cfg\([ \t]*target_os[ \t]*=[ \t]*"[^"]*"[ \t]*\)\]/) {
          os = line; sub(/^[^"]*"/, "", os); sub(/".*/, "", os)
          if (os != host) other_os = 1
        }
        adepth = count(t, "[") - count(t, "]")
        if (adepth > 0) in_attr = 1
        else if (attr_case) add_case(ctext)
        next
      }
      if (line ~ /^[ \t]*$/ || line ~ /^[ \t]*\/\//) next
      t = code(line)
      if (t ~ /^[ \t]*(pub(\([^)]*\))?[ \t]+)?(const[ \t]+)?(async[ \t]+)?(unsafe[ \t]+)?fn[ \t]+[A-Za-z0-9_]+/ && is_test) {
        name = t
        sub(/^[ \t]*(pub(\([^)]*\))?[ \t]+)?(const[ \t]+)?(async[ \t]+)?(unsafe[ \t]+)?fn[ \t]+/, "", name)
        match(name, /^[A-Za-z0-9_]+/)
        printf "%s|%s|%d|%d|%d|%d|%s\n", modpath(), substr(name, 1, RLENGTH), NR, cases, (is_rstest && cases == 0) ? 1 : 0, other_os || modos[nmod], ctexts
      }
      if (t ~ /^[ \t]*(pub(\([^)]*\))?[ \t]+)?mod[ \t]+[A-Za-z0-9_]+[ \t]*\{/) {
        name = t
        sub(/^[ \t]*(pub(\([^)]*\))?[ \t]+)?mod[ \t]+/, "", name)
        match(name, /^[A-Za-z0-9_]+/)
        nmod++; modname[nmod] = substr(name, 1, RLENGTH); moddepth[nmod] = depth
        modos[nmod] = other_os || modos[nmod - 1] # a module under another OS cfg: so are all its tests
      }
      depth += count(t, "{") - count(t, "}")
      while (nmod > 0 && depth <= moddepth[nmod]) nmod--
      reset()
    }
  '
}

# module path of a file: crates/c/src/a/b.rs -> a::b; a/mod.rs -> a; lib.rs/main.rs -> ""; crates/c/tests/x.rs -> "";
# crates/c/examples/x.rs and examples/x/main.rs -> ""; examples/x/a/b.rs -> a::b (relative to the example's root).
# Decided by the path after crates/<c>/ (in a case pattern * also matches "/": src/x/tests/a.rs is a module).
mod_path() {
  local p="$1" rel decl
  decl="${path_decl[$p]:-}"
  if [ -n "$decl" ]; then # named by #[path = "…"] in <declaring file>|<mod name>: that module's path
    rel="$(mod_path "${decl%|*}")"
    echo "${rel:+$rel::}${decl##*|}"
    return
  fi
  case "${p#crates/*/}" in
    tests/*) echo ""; return ;;
  esac
  case "$p" in
    */src/*) rel="${p#*/src/}" ;;
    */examples/*)
      # an example's root (<name>.rs, <name>/main.rs) has no module path; other files are modules of it
      rel="${p#*/examples/}"
      case "$rel" in */*) rel="${rel#*/}" ;; *) rel="main" ;; esac
      ;;
    *) rel="$p" ;;
  esac
  rel="${rel%.rs}"
  rel="${rel%/mod}"
  case "$rel" in lib | main) rel="" ;; esac
  echo "${rel//\//::}"
}

# files named by `#[path = "<file>"] mod <name>;`: <dir of the declaring file>/<file> -> "<declaring file>|<name>"
declare -A path_decl=()
while IFS= read -r decl_file; do
  while IFS="|" read -r name target; do
    path_decl["$(dirname "$decl_file")/$target"]="$decl_file|$name"
  done < <(awk '
    /^[ \t]*#\[path[ \t]*=[ \t]*"/ { v = $0; sub(/^[^"]*"/, "", v); sub(/".*/, "", v); next }
    v != "" && /^[ \t]*#\[/ { next }
    v != "" {
      if (match($0, /^[ \t]*(pub(\([^)]*\))?[ \t]+)?mod[ \t]+[A-Za-z0-9_]+/)) { m = substr($0, 1, RLENGTH); sub(/.*mod[ \t]+/, "", m); print m "|" v }
      v = ""
    }
  ' "$decl_file")
done < <(grep -rlE '^[[:space:]]*#\[path[[:space:]]*=' crates --include='*.rs' 2>/dev/null)

# package of a file under crates/<c>/: the [package] name in crates/<c>/Cargo.toml, else <c>
crate_pkg() {
  local c="${1#crates/}" name=""
  c="${c%%/*}"
  name="$(awk '/^\[/ { p = ($0 == "[package]") } p && /^name[ \t]*=/ { sub(/^name[ \t]*=[ \t]*"/, ""); sub(/".*/, ""); print; exit }' "crates/$c/Cargo.toml" 2>/dev/null)"
  echo "${name:-$c}"
}

# bin_ok <binary id> <entry>: the red line's binary id (4th field) is one the entry's test runs in: its package is
# the file's crate; a test in crates/<c>/tests/<stem>.rs runs in the binary <stem> (one deeper in tests/ matches no
# binary: fails safe), any other in the lib or a bin target (<pkg> or <pkg>::bin/<name>)
bin_ok() {
  local b="$1" i="$2" part="" rest
  [ "${b%%::*}" = "${e_pkg[$i]}" ] || return 1
  case "$b" in *::*) part="${b#*::}" ;; esac
  rest="${e_file[$i]#crates/*/}"
  case "$rest" in
    tests/*) rest="${rest#tests/}"; [ "$part" = "${rest%.rs}" ] ;;
    examples/*) rest="${rest#examples/}"; rest="${rest%%/*}"; [ "$part" = "example/${rest%.rs}" ] ;;
    *) [ -z "$part" ] || [ "${part#bin/}" != "$part" ] ;;
  esac
}

# renames against base: destination -> source
declare -A rename_src=()
while IFS= read -r -d "" _ && IFS= read -r -d "" src && IFS= read -r -d '' dst; do
  rename_src[$dst]="$src"
done < <(git diff -M --diff-filter=R --name-status -z "$base" -- '*.rs')

mapfile -d '' -t files < <({ git diff --name-only -z --no-renames --diff-filter=AM "$base" -- '*.rs'; git ls-files -z --others --exclude-standard -- '*.rs'; } | sort -zu)

# new_cases <base case texts> <case texts>: the 1-based positions of the case texts not in the base ones (compared as a
# multiset: a reordered or edited case is new), space-separated
new_cases() {
  local -a old cur
  local i j want=""
  IFS=$'\036' read -r -a old <<<"$1"
  IFS=$'\036' read -r -a cur <<<"$2"
  for i in "${!cur[@]}"; do
    for j in "${!old[@]}"; do
      if [ "${old[$j]}" = "${cur[$i]}" ]; then unset 'old[j]'; continue 2; fi
    done
    want="$want $((i + 1))"
  done
  echo "${want# }"
}

# entries: file, line, name, need, cases(0 = plain), values-only, full module path, other os, package, wanted cases
e_file=() e_line=() e_name=() e_need=() e_cases=() e_values=() e_mod=() e_os=() e_pkg=() e_want=()
for f in "${files[@]}"; do
  [ -f "$f" ] || continue
  declare -A base_texts=()
  by_name=0
  fmp="$(mod_path "$f")"
  if [ -n "${rename_src[$f]:-}" ]; then
    by_name=1
    while IFS="|" read -r bm n _ _ _ _ ct; do
      base_texts[$n]="${base_texts[$n]:+${base_texts[$n]}$'\036'}$ct"
    done < <(git show "$base:${rename_src[$f]}" 2>/dev/null | tests_of)
  elif git cat-file -e "$base:$f" 2>/dev/null; then
    while IFS="|" read -r bm n _ _ _ _ ct; do
      bmp="${fmp:+$fmp}${bm:+${fmp:+::}$bm}"
      k="${bmp:+$bmp::}$n"
      base_texts[$k]="${base_texts[$k]:+${base_texts[$k]}$'\036'}$ct"
    done < <(git show "$base:$f" 2>/dev/null | tests_of)
  fi
  while IFS="|" read -r im n l c v o ct; do
    mp="${fmp:+$fmp}${im:+${fmp:+::}$im}"
    if [ "$by_name" -eq 1 ]; then k="$n"; else k="${mp:+$mp::}$n"; fi
    want=""
    if [ "$c" -gt 0 ]; then want="$(new_cases "${base_texts[$k]:-}" "$ct")"; fi
    if [ -z "${base_texts[$k]+x}" ] && [ "$c" -eq 0 ]; then
      need=1
    elif [ -n "$want" ]; then
      need=$(wc -w <<<"$want")
    else
      continue
    fi
    e_file+=("$f"); e_line+=("$l"); e_name+=("$n"); e_need+=("$need"); e_cases+=("$c"); e_values+=("$v"); e_mod+=("$mp"); e_os+=("$o")
    e_pkg+=("$(crate_pkg "$f")"); e_want+=("$want")
  done < <(tests_of <"$f")
  unset base_texts
done

# valid red lines (first and 4th fields: test path, binary id) and foreign lines
valid=() valid_bin=()
bad=0
if [ -f "$red_file" ]; then
  while IFS= read -r line; do
    [[ "$line" =~ ^[[:space:]]*$ ]] && continue
    IFS=$'\t' read -r f1 f2 _ f4 _ <<<"$line"
    case "$f2" in
      before-code | "broken "?*:[0-9]*) valid+=("$f1"); valid_bin+=("$f4") ;;
      *) echo "not written by prove-red: $line"; bad=$((bad + 1)) ;;
    esac
  done <"$red_file"
fi

# No new test in the diff but valid red lines: each line must be for a test fn that a changed .rs file of this checkout
# (committed, uncommitted or untracked: $files) still has, as a fix that extends an existing test does. A line whose fn
# no changed file has belongs to the tests of another checkout: the check ran in the wrong one. The fn of a line is
# its last path segment; for an rstest case (<fn>::case_<n>…) the segment before the case, and for a #[values] run
# (<fn>::<param>_<n>_…) the segment before the run as well.
if [ "${#e_name[@]}" -eq 0 ] && [ "${#valid[@]}" -gt 0 ]; then
  declare -A fns_now=()
  if [ "${#files[@]}" -gt 0 ]; then
    while read -r _ n; do fns_now[$n]=1; done < <(grep -ohE '(^|[^A-Za-z0-9_])fn[[:space:]]+[A-Za-z_][A-Za-z0-9_]*' -- "${files[@]}" | sed -E 's/.*fn[[:space:]]+/fn /')
  fi
  # has_fn <name>: a changed .rs file has `fn <name>` (an empty name, e.g. of a line "::", has none)
  has_fn() { [ -n "$1" ] && [ -n "${fns_now[$1]+x}" ]; }
  foreign=()
  for r in "${!valid[@]}"; do
    IFS=: read -r -a segs <<<"${valid[$r]//::/:}"
    last="${segs[-1]}" shown="${segs[-1]}" ok=""
    has_fn "$last" && ok=1
    for s in "${!segs[@]}"; do
      # an rstest case: the fn is the segment before the first case_<n>
      if [ "$s" -gt 0 ] && [[ "${segs[$s]}" =~ ^case_[0-9]+ ]]; then
        shown="${segs[$((s - 1))]}"
        has_fn "$shown" && ok=1
        break
      fi
    done
    # a #[values] run of an rstest without cases
    if [ -z "$ok" ] && [ "${#segs[@]}" -gt 1 ] && [[ "$last" =~ ^[A-Za-z_][A-Za-z0-9_]*_[0-9]+(_|$) ]] && has_fn "${segs[-2]}"; then ok=1; fi
    [ -n "$ok" ] || foreign+=("${shown:-(empty)}")
  done
  if [ "${#foreign[@]}" -gt 0 ]; then
    listed="$(printf '%s, ' "${foreign[@]:0:5}")"
    listed="${listed%, }"
    [ "${#foreign[@]}" -le 5 ] || listed="$listed, …"
    advice="run the copy in the worktree that holds the tests"
    [ "${#files[@]}" -gt 0 ] || advice="no .rs change here: a bash-only package skips check-red; else $advice"
    echo "check-red: the red log has $((${#valid[@]} + bad)) lines but $ROOT has no new tests against $base, and no changed .rs file there has the fn of ${#foreign[@]} of them ($listed); $advice"
    echo "check-red: FAILED (0 new tests, $((${#valid[@]} + bad)) red lines)"
    exit 1
  fi
fi

# lines by key prefix: "<p>" -> the lines whose first field is <p> or starts with "<p>::" (each line under every
# prefix of its path), so a test looks only at the lines of its key instead of all of them
declare -A by_prefix=()
for r in "${!valid[@]}"; do
  p="${valid[$r]}"
  while :; do
    [ -z "$p" ] || by_prefix[$p]+=" $r" # a line "::" has an empty prefix: no key is empty
    case "$p" in *::*) p="${p%::*}" ;; *) break ;; esac
  done
done

total=0
missing=0
used=()
for i in "${!e_name[@]}"; do
  n="${e_name[$i]}" need="${e_need[$i]}" mp="${e_mod[$i]}"
  if [ "${e_os[$i]}" -eq 1 ]; then echo "not runnable here: ${e_file[$i]}:${e_line[$i]} $n (cfg target_os)"; continue; fi
  key="${mp:+$mp::}$n" # the full key: module path from the file and inline modules, then the fn
  found=0
  declare -A got_case=()
  for r in ${by_prefix[$key]:-}; do
    f1="${valid[$r]}"
    if [ "${e_cases[$i]}" -gt 0 ]; then
      # a case counts once: its runs under #[values] (case_1_x::p_1_…, case_1_x::p_2_…) share the case_<n> prefix
      case "$f1" in "$key::case_"*) ;; *) continue ;; esac
      bin_ok "${valid_bin[$r]}" "$i" || continue
      rest="${f1#"$key::case_"}"
      nr="${rest%%[!0-9]*}"
      used[r]=1
      got_case[$((10#${nr:-0}))]=1 # as a number: case_01 once a fn has 10 cases or more; no case is 0
      continue
    elif [ "${e_values[$i]}" -eq 1 ]; then
      # the field is the key (fixtures only) or a run of it: <key>::<param>_<n>_… (not a test of a module named
      # like the fn: fn and mod live in different namespaces)
      [ "$f1" = "$key" ] || [[ "$f1" =~ ^"$key"::[A-Za-z_][A-Za-z0-9_]*_[0-9]+(_|::|$) ]] || continue
    else
      [ "$f1" = "$key" ] || continue
    fi
    # only a line of a binary the test runs in counts (a line without a binary id counts for nothing)
    bin_ok "${valid_bin[$r]}" "$i" || continue
    used[r]=1
    found=$((found + 1))
  done
  lacking=""
  for p in ${e_want[$i]}; do
    if [ -n "${got_case[$p]+x}" ]; then found=$((found + 1)); else lacking="$lacking, case_$p"; fi
  done
  total=$((total + need))
  if [ "$found" -lt "$need" ]; then
    if [ "${e_cases[$i]}" -gt 0 ]; then
      echo "missing case: ${e_file[$i]}:${e_line[$i]} $n ($found of $need cases red): ${lacking#, }"
    else
      echo "missing: ${e_file[$i]}:${e_line[$i]} $n"
    fi
    missing=$((missing + need - found))
  fi
done

# information only: a test can be renamed after its red proof
for r in "${!valid[@]}"; do
  [ -n "${used[r]+x}" ] || echo "unmatched red: ${valid[$r]}"
done

if [ "$missing" -eq 0 ] && [ "$bad" -eq 0 ]; then echo "check-red: OK ($total new tests, all red)"; exit 0; fi
if [ "$missing" -eq 0 ]; then echo "check-red: FAILED (0 missing, $bad not written by prove-red)"; exit 1; fi
echo "check-red: FAILED ($missing missing)"
exit 1
