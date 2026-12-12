#!/usr/bin/env bash
# package-linux.sh — packs the Linux binary and a README into <out-dir>/<name>.tar.gz.
#
# Usage:
#   package-linux.sh <binary> <out-dir> <name>
#       result: <out-dir>/<name>.tar.gz holding <name>/oh3-studio-manager (mode 755) and <name>/README.txt
#
# Exit codes: 0 ok, 1 packing failed, 2 binary missing, 3 usage error.

set -eu
[ "$#" -eq 3 ] || { sed -n '2,8p' "$0"; exit 3; }
binary="$1" out="$2" name="$3"
here="$(cd "$(dirname "$0")" && pwd)"
[ -f "$binary" ] || { echo "package-linux: binary '$binary' not found" >&2; exit 2; }
mkdir -p "$out"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
install -m 755 "$binary" "$stage/$name/oh3-studio-manager"
install -m 644 "$here/linux/README.txt" "$stage/$name/README.txt"
# Fixed order, no owner information: the same input gives the same archive layout.
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$out/$name.tar.gz" "$name"
echo "$out/$name.tar.gz"
