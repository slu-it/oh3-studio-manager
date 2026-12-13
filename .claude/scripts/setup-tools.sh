#!/usr/bin/env bash
# setup-tools.sh — installs the cargo tools the scripts need, if missing: cargo-nextest, cargo-mutants; on Linux also
# lld (apt), which mutation-check.sh links its mutant builds with.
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
if [ "$(uname -s)" = "Linux" ]; then
  tools="$tools lld"
  command -v ld.lld >/dev/null 2>&1 || missing+=(lld)
fi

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
  if [ "$t" = "lld" ]; then
    { sudo apt-get update -qq >/dev/null \
      && sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq lld >/dev/null; } \
      || { echo "setup-tools: install of lld FAILED"; exit 1; }
  else
    cargo install --locked "$t" || { echo "setup-tools: install of $t FAILED"; exit 1; }
  fi
done
echo "setup-tools: installed ${missing[*]}"
