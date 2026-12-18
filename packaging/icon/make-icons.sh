#!/usr/bin/env bash
# make-icons.sh — renders packaging/icon/AppIcon.svg into the two committed icon files (ADR 0020).
#
# Usage:
#   make-icons.sh     takes no arguments; paths are fixed relative to this script
#       writes:  packaging/macos/AppIcon.icns       (PNG entries, built by write-icns.py; works on Linux)
#                crates/oh3-app/assets/app-icon.png (512x512 RGBA, the icon the app hands to eframe)
#
# Needs rsvg-convert (apt: librsvg2-bin, brew: librsvg) and python3. Both tools are checked before anything is written.
# Deterministic for the same SVG and the same rsvg-convert/cairo version; another version (e.g. brew librsvg on a Mac)
# may write different bytes.
#
# Exit codes: 0 ok, 2 a needed tool missing, 3 usage error.

set -eu
[ "$#" -eq 0 ] || { sed -n '2,14p' "$0"; exit 3; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/../.."
for need in "rsvg-convert:librsvg2-bin (apt) or librsvg (brew)" "python3:python3"; do
  command -v "${need%%:*}" >/dev/null || { echo "make-icons: '${need%%:*}' not found (package: ${need#*:})" >&2; exit 2; }
done

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for size in 16 32 64 128 256 512 1024; do
  rsvg-convert -w "$size" -h "$size" -o "$tmp/$size.png" "$here/AppIcon.svg"
done

icns="$here/../macos/AppIcon.icns"
python3 -I "$here/write-icns.py" "$icns" \
  "icp4=$tmp/16.png" "icp5=$tmp/32.png" "ic07=$tmp/128.png" "ic08=$tmp/256.png" "ic09=$tmp/512.png" \
  "ic10=$tmp/1024.png" "ic11=$tmp/32.png" "ic12=$tmp/64.png" "ic13=$tmp/256.png" "ic14=$tmp/512.png"
cp "$tmp/512.png" "$root/crates/oh3-app/assets/app-icon.png"
echo "$icns"
echo "$root/crates/oh3-app/assets/app-icon.png"
