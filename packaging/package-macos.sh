#!/usr/bin/env bash
# package-macos.sh — builds "OH3 Studio Manager.app" from the macOS binary (with the app icon, macos/AppIcon.icns),
# signs it ad-hoc, wraps it in a dmg.
#
# Usage:
#   package-macos.sh <binary> <version> <out-dir> <name> [--app-only]
#       <version>   workspace version, e.g. 1.2.3-rc.1; the bundle gets the numeric part 1.2.3 (Apple wants numbers)
#       result:     <out-dir>/OH3 Studio Manager.app and <out-dir>/<name>.dmg (volume holds the app and an
#                   Applications symlink)
#       --app-only  stop after building the bundle: no codesign, no dmg (to check the layout on Linux)
#   Without --app-only, a missing codesign or hdiutil is an error, never skipped. hdiutil is tried up to 3 times;
#   HDIUTIL_RETRY_PAUSE (seconds, default 5) is the pause between attempts (tests set 0).
#
# Exit codes: 0 ok, 1 packing failed (also: hdiutil failed 3 times), 2 binary or macOS tool missing, 3 usage error.

set -eu
[ "$#" -eq 4 ] || { [ "$#" -eq 5 ] && [ "$5" = "--app-only" ]; } || { sed -n '2,15p' "$0"; exit 3; }
binary="$1" version="$2" out="$3" name="$4" app_only="${5:-}"
here="$(cd "$(dirname "$0")" && pwd)"
[ -f "$binary" ] || { echo "package-macos: binary '$binary' not found" >&2; exit 2; }
if [ -z "$app_only" ]; then
  for tool in codesign hdiutil; do
    command -v "$tool" >/dev/null || { echo "package-macos: '$tool' not found (macOS only; use --app-only)" >&2; exit 2; }
  done
fi
numeric="${version%%-*}"
case "$numeric" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "package-macos: version '$version' is not X.Y.Z[-pre]" >&2; exit 3 ;;
esac

mkdir -p "$out"
app="$out/OH3 Studio Manager.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$binary" "$app/Contents/MacOS/oh3-studio-manager"
sed "s/@VERSION@/$numeric/g" "$here/macos/Info.plist.in" > "$app/Contents/Info.plist"
install -m 644 "$here/macos/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
echo "$app"
[ -z "$app_only" ] || exit 0

codesign --force --deep --sign - "$app"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
# hdiutil sometimes fails with "Resource busy" on GitHub's macOS runners: at most 3 attempts, then give up.
made=""
for attempt in 1 2 3; do
  if hdiutil create -volname "OH3 Studio Manager" -srcfolder "$stage" -ov -format UDZO "$out/$name.dmg"; then
    made=yes
    break
  fi
  [ "$attempt" -lt 3 ] && sleep "${HDIUTIL_RETRY_PAUSE:-5}"
done
[ -n "$made" ] || { echo "package-macos: hdiutil failed 3 times" >&2; exit 1; }
echo "$out/$name.dmg"
