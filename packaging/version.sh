#!/usr/bin/env bash
# version.sh — prints the workspace version ([workspace.package] version), as used by oh3-app.
#
# Usage:
#   version.sh        prints e.g. "0.1.0" (no "v" prefix)
#
# Needs cargo and jq. Works from any directory.
#
# Exit codes: 0 printed, 1 version not found or tool failed, 3 usage error.

set -u
[ "$#" -eq 0 ] || { sed -n '2,9p' "$0"; exit 3; }
root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(cd "$root" && cargo metadata --no-deps --format-version 1 --locked 2>/dev/null \
  | jq -r '.packages[] | select(.name == "oh3-app") | .version')"
if [ -z "$version" ] || [ "$version" = "null" ]; then
  echo "version.sh: could not read the version of package oh3-app" >&2
  exit 1
fi
echo "$version"
