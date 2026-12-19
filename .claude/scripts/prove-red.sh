#!/usr/bin/env bash
# prove-red.sh — runs tests that must fail and appends one line per failing test to the red log.
#
# Usage:
#   prove-red.sh --red <file> [<crate>…] -E '<nextest filter>' [--ui --display <n>]
#       a test written before its code: runs verify.sh --no-lint on the filter; red = the test fails on its
#       assertion. Appends "<test path>\tbefore-code\t<first message line of the panic>\t<binary id>" per failing
#       test (binary id as nextest prints it: oh3-core, oh3-ui, oh3-app::bin/oh3-studio-manager, oh3-app::window_smoke).
#       --ui [--display <n>] runs the #[ignore]d window tests the way verify.sh --ui does (--display needs --ui).
#   prove-red.sh --red <file> [<crate>…] -E '<filter>' --break <path>:<line> [--with '<text>']
#       a test written after its code: replaces that line of <path> (default: with nothing, the line stays so later
#       line numbers do not move) for the run and restores the file after (also on INT/TERM; sha256 checked).
#       The appended lines say "broken <path>:<line>" instead of "before-code". Refuses (exit 3) a test file, a line
#       past the end and a line of the file's inline test module (`#[cfg(test)]` through the closing brace of its
#       `mod <x> { … }`; production lines below other #[cfg(test)] items such as a helper fn or `mod x_tests;` are
#       not refused). Works on uncommitted files.
#
# Not red (nothing logged for it): a compile error (under --break also a line that does not parse), a
# todo!()/unimplemented!() panic, a hang or crash (timeout, SIGSEGV, SIGABRT), a filter that matched no test, a test
# that passed ("stayed green": the tests `cargo nextest list` shows for the filter minus the failing ones). A run
# without any red test fails. A relative --red path is relative to the caller's directory.
# Digest: "red: <name>" / "not red: <name> (<reason>)" per test; last line "prove-red: OK (<n> red)" or
# "prove-red: FAILED (<reason>)".
# Exit codes: 0 OK, 1 FAILED, 2 the broken file could not be restored, 3 usage error or refused break.

set -u
start_dir="$PWD"
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

red_file=""
filter=""
break_spec=""
with_text=""
with_given=0
ui=0
display=""
crates=()
while [ $# -gt 0 ]; do
  case "$1" in
    --red) shift; red_file="${1:-}" ;;
    -E) shift; filter="${1:-}" ;;
    --ui) ui=1 ;;
    --display) shift; display="${1:-}" ;;
    --break) shift; break_spec="${1:-}" ;;
    --with) shift; with_text="${1:-}"; with_given=1 ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    -*) echo "prove-red: unknown option $1"; exit 3 ;;
    *) crates+=("$1") ;;
  esac
  shift
done
if [ -z "$red_file" ] || [ -z "$filter" ]; then
  echo "prove-red: usage: prove-red.sh --red <file> [<crate>…] -E '<filter>' [--break <path>:<line> [--with '<text>']]"
  exit 3
fi
if [ "$with_given" -eq 1 ] && [ -z "$break_spec" ]; then echo "prove-red: --with needs --break"; exit 3; fi
if [ -n "$display" ] && [ "$ui" -eq 0 ]; then echo "prove-red: --display needs --ui"; exit 3; fi
case "$red_file" in /*) ;; *) red_file="$start_dir/$red_file" ;; esac
ui_args=()
if [ "$ui" -eq 1 ]; then
  ui_args=(--ui)
  [ -n "$display" ] && ui_args+=(--display "$display")
fi

# --- the break
copy=""
target=""
orig_sha=""
restored=1
restore() {
  [ "$restored" -eq 1 ] && return 0
  restored=1
  cat "$copy" >"$target" 2>/dev/null
  if [ "$(sha256sum "$target" | cut -d' ' -f1)" != "$orig_sha" ]; then
    echo "prove-red: restore failed: $break_path, copy at $copy"
    exit 2
  fi
  rm -f "$copy"
}
if [ -n "$break_spec" ]; then
  break_path="${break_spec%:*}"
  break_line="${break_spec##*:}"
  case "$break_line" in '' | *[!0-9]*) echo "prove-red: --break wants <path>:<line>"; exit 3 ;; esac
  if printf '%s' "$break_path" | grep -qE '(^|/)tests?(/|\.rs$)|_tests\.rs$'; then
    echo "prove-red: $break_path is a test file: breaking a test file proves nothing"
    exit 3
  fi
  case "$break_path" in /*) target="$break_path" ;; *) target="$ROOT/$break_path" ;; esac
  if [ ! -f "$target" ]; then echo "prove-red: no such file: $break_path"; exit 3; fi
  total="$(awk 'END { print NR }' "$target")"
  if [ "$break_line" -lt 1 ] || [ "$break_line" -gt "$total" ]; then
    echo "prove-red: line $break_line is past the end of $break_path ($total lines)"
    exit 3
  fi
  # the inline test module: from its #[cfg(test)] line (attributes, also over several lines, blank and comment lines
  # may follow; the mod may sit on the same line) through the closing brace of its `mod <x> {` block, by brace depth
  # with strings, chars and comments left out (as check-red.sh does); other #[cfg(test)] items (a helper fn) end at
  # their own line
  test_from="$(awk -v n="$break_line" '
    function count(s, ch,   k, i) { k = 0; for (i = 1; i <= length(s); i++) if (substr(s, i, 1) == ch) k++; return k }
    function code(s,   t) { t = s; gsub(/"([^"\\]|\\.)*"/, "", t); gsub(chr, "", t); sub(/\/\/.*/, "", t); return t }
    BEGIN { q = sprintf("%c", 39); chr = q "[^" q "]" q; depth = 0; pend = 0; in_mod = 0; in_attr = 0 }
    {
      t = code($0)
      if (in_mod && NR == n) { print from; exit }
      if (in_attr) { adepth += count(t, "[") - count(t, "]"); if (adepth <= 0) in_attr = 0; next }
      if (!in_mod) {
        rest = ""
        if (t ~ /^[ \t]*#\[cfg\(test\)\]/) { pend = NR; rest = t; sub(/^[ \t]*#\[cfg\(test\)\][ \t]*/, "", rest) }
        else if (pend && t ~ /^[ \t]*#\[/) { adepth = count(t, "[") - count(t, "]"); if (adepth > 0) in_attr = 1 }
        else if (pend && t !~ /^[ \t]*$/) rest = t
        if (pend && rest ~ /^[ \t]*(pub(\([^)]*\))?[ \t]+)?mod[ \t]+[A-Za-z0-9_]+/) {
          if (n >= pend && n <= NR) { print pend; exit }
          in_mod = 1; from = pend; mdepth = depth
        } else if (rest != "") pend = 0
      }
      depth += count(t, "{") - count(t, "}")
      if (in_mod && depth <= mdepth) { in_mod = 0; pend = 0 }
    }
  ' "$target")"
  if [ -n "$test_from" ]; then
    echo "prove-red: line $break_line is inside the inline test module of $break_path (from line $test_from):" \
      "breaking a test proves nothing"
    exit 3
  fi
  copy="$(mktemp)"
  cp -p "$target" "$copy"
  orig_sha="$(sha256sum "$target" | cut -d' ' -f1)"
  restored=0
  trap restore EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  tmp="$(mktemp)"
  WITH="$with_text" awk -v n="$break_line" 'NR == n { print ENVIRON["WITH"]; next } { print }' "$copy" >"$tmp"
  cat "$tmp" >"$target"
  rm -f "$tmp"
  how="broken $break_path:$break_line"
else
  how="before-code"
fi

# --- run verify
out="$(mktemp)"
"$ROOT/.claude/scripts/verify.sh" --no-lint ${ui_args[@]+"${ui_args[@]}"} ${crates[@]+"${crates[@]}"} -E "$filter" >"$out" 2>&1
last="$(tail -n 1 "$out")"
log="$(sed -n 's/^log=//p' "$out" | head -1)"
restore
rm -f "$copy" 2>/dev/null

finish_with() { # <reason>
  echo "prove-red: FAILED ($1)"
  rm -f "$out"
  exit 1
}

nred=0
nnot=0
# under a break, a line that does not parse ends in cargo fmt (verify formats first): the same as a compile error
if [ -n "$break_spec" ] && [ "$last" = "verify: FAILED (cargo fmt)" ]; then last="verify: FAILED (compile)"; fi
case "$last" in
  "verify: FAILED (compile)")
    echo "prove-red: a compile error is not red"
    if [ -n "$break_spec" ] && [ "$with_given" -eq 0 ]; then echo "the break does not compile: give --with '<line text>'"; fi
    if [ -n "$break_spec" ] && [ "$with_given" -eq 1 ]; then echo "the break does not compile: change --with"; fi
    finish_with "compile error" ;;
  "verify: INCOMPLETE (no tests matched"* | "verify: INCOMPLETE (0 tests ran"*)
    echo "prove-red: the filter matched no test"
    finish_with "no test matched" ;;
  "verify: FAILED (tests)" | "verify: INCOMPLETE (clippy skipped; tests passed)") ;;
  *) finish_with "verify ended: $last" ;;
esac
if [ -z "$log" ] || [ ! -f "$log" ]; then finish_with "no verify log"; fi

# failing tests (FAIL, and the hangs and crashes verify.sh also counts) with the first message line of their panic
failing="$(awk '
  /^ *(FAIL|SIGSEGV|SIGABRT|TIMEOUT) \[/ {
    cur = $NF; kind = $1
    if (!(cur in seen)) { seen[cur] = kind; bin[cur] = $(NF - 1); order[++n] = cur }
    want = 0; next
  }
  /panicked at .*:[0-9]+:[0-9]+:$/ { if (cur != "" && !(cur in reason)) want = 1; next }
  want == 1 { line = $0; sub(/^[ \t]+/, "", line); reason[cur] = line; want = 0; next }
  END {
    for (i = 1; i <= n; i++) {
      c = order[i]; r = reason[c]
      if (r == "") r = "(no panic message)"
      gsub(/\t/, " ", r)
      printf "%s\t%s\t%s\t%s\n", c, seen[c], bin[c], r
    }
  }
' "$log")"

failing_names=""
while IFS=$'\t' read -r name kind bin reason; do
  [ -z "$name" ] && continue
  failing_names="$failing_names$name"$'\n'
  case "$kind" in
    TIMEOUT) echo "not red: $name (timeout)"; nnot=$((nnot + 1)); continue ;;
    SIGSEGV) echo "not red: $name (sigsegv)"; nnot=$((nnot + 1)); continue ;;
    SIGABRT) echo "not red: $name (sigabrt)"; nnot=$((nnot + 1)); continue ;;
  esac
  case "$reason" in
    "not yet implemented"* | "not implemented"*)
      echo "not red: $name (todo!() is not red)"
      nnot=$((nnot + 1)) ;;
    *)
      printf '%s\t%s\t%s\t%s\n' "$name" "$how" "$reason" "$bin" >>"$red_file"
      echo "red: $name"
      nred=$((nred + 1)) ;;
  esac
done <<<"$failing"

# tests that passed: the log lists failures only, so take the names nextest lists for the same selection and
# remove the failing ones
list_args=(nextest list --message-format oneline)
for c in ${crates[@]+"${crates[@]}"}; do list_args+=(-p "$c"); done
if [ "$ui" -eq 1 ]; then
  list_args+=(--profile ui --run-ignored only -E "($filter) and kind(test) and binary(/^window_/)")
else
  list_args+=(-E "$filter")
fi
names="$(cargo "${list_args[@]}" 2>/dev/null | awk '{ print $NF }')"
found=0
while IFS= read -r name; do
  [ -z "$name" ] && continue
  if ! printf '%s' "$failing_names" | grep -qxF -- "$name"; then
    echo "not red: $name (stayed green)"
    nnot=$((nnot + 1))
    found=1
  fi
done <<<"$names"
if [ "$found" -eq 0 ] && [ -z "$names" ]; then
  # no list: fall back on nextest's own count (the Summary line, not the tests' stdout)
  passed="$(grep -E '^ *Summary \[' "$log" | tail -1 | sed -n 's/.*[ :]\([0-9][0-9]*\) passed.*/\1/p')"
  if [ "${passed:-0}" -gt 0 ]; then
    echo "not red: $passed test(s) of the filter (stayed green; names not available)"
    nnot=$((nnot + 1))
  fi
fi

rm -f "$out"
if [ "$nnot" -gt 0 ]; then echo "prove-red: FAILED ($nnot not red)"; exit 1; fi
if [ "$nred" -eq 0 ]; then echo "prove-red: FAILED (no test red)"; exit 1; fi
echo "prove-red: OK ($nred red)"
