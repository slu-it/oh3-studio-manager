#!/usr/bin/env bash
# setup-tools.sh — installs the cargo tools the scripts need, if missing: cargo-nextest, cargo-mutants; on aarch64
# Linux also lld (optional), which mutation-check.sh links its mutant builds with (x86_64 uses rust-lld already).
#
# Usage: setup-tools.sh            install what is missing (cargo install --locked, takes minutes the first time;
#                                  lld via apt)
#        setup-tools.sh --check    only report what is missing
#
# Exit codes: 0 all present (or installed; a failed lld install only warns), 1 something missing (--check) or a cargo
#             tool's install failed.

set -u
tools="cargo-nextest cargo-mutants"
missing=()
for t in $tools; do
  sub="${t#cargo-}"
  cargo "$sub" --version >/dev/null 2>&1 || missing+=("$t")
done
want_lld=0
if [ "$(uname -s)-$(uname -m)" = "Linux-aarch64" ]; then
  tools="$tools lld"
  command -v ld.lld >/dev/null 2>&1 || want_lld=1
fi

if [ "${#missing[@]}" -eq 0 ] && [ "$want_lld" -eq 0 ]; then
  echo "setup-tools: all present ($tools)"
  exit 0
fi
if [ "${1:-}" = "--check" ]; then
  [ "$want_lld" -eq 1 ] && echo "setup-tools: optional lld missing (mutant builds use the default linker)"
  [ "${#missing[@]}" -eq 0 ] && exit 0
  echo "setup-tools: missing ${missing[*]} — run .claude/scripts/setup-tools.sh"
  exit 1
fi
for t in "${missing[@]}"; do
  echo "setup-tools: installing $t"
  cargo install --locked "$t" || { echo "setup-tools: install of $t FAILED"; exit 1; }
done
if [ "$want_lld" -eq 1 ]; then
  echo "setup-tools: installing lld"
  if { sudo apt-get update -qq >/dev/null \
      && sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq lld >/dev/null; }; then
    missing+=(lld)
  else
    echo "setup-tools: lld not installed (apt failed); mutant builds use the default linker"
  fi
fi
[ "${#missing[@]}" -gt 0 ] && echo "setup-tools: installed ${missing[*]}"
exit 0
