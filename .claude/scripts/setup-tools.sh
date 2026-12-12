#!/usr/bin/env bash
# setup-tools.sh — installs the cargo tools the scripts need, if missing: cargo-nextest, cargo-mutants.
#
# Usage: setup-tools.sh            install what is missing (cargo install --locked; takes minutes the first time)
#        setup-tools.sh --check    only report what is missing
#
# Exit codes: 0 all present (or installed), 1 something missing (--check) or an install failed.

set -u
tools="cargo-nextest cargo-mutants"
missing=()
for t in $tools; do
  sub="${t#cargo-}"
  cargo "$sub" --version >/dev/null 2>&1 || missing+=("$t")
done

if [ "${#missing[@]}" -eq 0 ]; then
  echo "setup-tools: all present ($tools)"
  exit 0
fi
if [ "${1:-}" = "--check" ]; then
  echo "setup-tools: missing ${missing[*]} — run .claude/scripts/setup-tools.sh"
  exit 1
fi
for t in "${missing[@]}"; do
  echo "setup-tools: installing $t"
  cargo install --locked "$t" || { echo "setup-tools: install of $t FAILED"; exit 1; }
done
echo "setup-tools: installed ${missing[*]}"
