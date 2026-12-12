#!/usr/bin/env bash
# test-packaging.sh — tests the packaging scripts with dummy binaries (no cargo build needed, except version.sh).
#
# Usage:
#   test-packaging.sh     runs all cases, prints PASS/FAIL per case
#
# Needs bash, tar, python3, jq and cargo (version.sh). Runs on Linux and macOS.
#
# Exit codes: 0 all cases pass, 1 at least one case failed.

set -u
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0

pass() { echo "PASS $1"; }
fail() { echo "FAIL $1: $2"; fails=$((fails + 1)); }

# expect_exit <case> <expected code> <command...>: the command's stdout+stderr go to $work/out.
expect_exit() {
  local name="$1" want="$2" got
  shift 2
  "$@" >"$work/out" 2>&1
  got=$?
  if [ "$got" -eq "$want" ]; then pass "$name"; else fail "$name" "exit $got, wanted $want ($(head -c 200 "$work/out"))"; fi
}

expect_out() { # <case> <fixed string that must be in $work/out>
  if grep -qxF -- "$2" "$work/out"; then pass "$1"; else fail "$1" "output lacks line '$2'"; fi
}

# --- version.sh
ws_version="$("$here/version.sh")"
if [[ "$ws_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]]; then pass "version.sh prints $ws_version"; else fail "version.sh" "got '$ws_version'"; fi

# --- check-tag.sh
tag="v$ws_version"
expect_exit "check-tag: $tag equals workspace version" 0 "$here/check-tag.sh" "$tag"
expect_out "check-tag: prints version" "version=$ws_version"
expect_exit "check-tag: v0.1.0 against 0.1.0" 0 "$here/check-tag.sh" v0.1.0 0.1.0
expect_out "check-tag: v0.1.0 prerelease=false" "prerelease=false"
expect_exit "check-tag: v1.2.3-rc.1 against 1.2.3-rc.1" 0 "$here/check-tag.sh" v1.2.3-rc.1 1.2.3-rc.1
expect_out "check-tag: v1.2.3-rc.1 prerelease=true" "prerelease=true"
expect_exit "check-tag: v0.1.0-rc.1 vs workspace version is a mismatch" 2 "$here/check-tag.sh" v0.1.0-rc.1 0.1.0
expect_exit "check-tag: v9.9.9 vs workspace version is a mismatch" 2 "$here/check-tag.sh" v9.9.9
expect_exit "check-tag: 0.1.0 (no v) rejected" 1 "$here/check-tag.sh" 0.1.0 0.1.0
expect_exit "check-tag: v01.0.0 (leading zero) rejected" 1 "$here/check-tag.sh" v01.0.0 01.0.0
expect_exit "check-tag: v1.0 rejected" 1 "$here/check-tag.sh" v1.0 1.0
expect_exit "check-tag: v1.0.0+build rejected" 1 "$here/check-tag.sh" v1.0.0+build 1.0.0+build
expect_exit "check-tag: v1.0.0-01 (numeric pre-release with leading zero) rejected" 1 "$here/check-tag.sh" v1.0.0-01 1.0.0-01
expect_exit "check-tag: v1.0.0-rc.01 rejected" 1 "$here/check-tag.sh" v1.0.0-rc.01 1.0.0-rc.01
expect_exit "check-tag: v1.0.0-0a (alphanumeric identifier may start with 0) accepted" 0 "$here/check-tag.sh" v1.0.0-0a 1.0.0-0a
expect_out "check-tag: v1.0.0-0a prerelease=true" "prerelease=true"
expect_exit "check-tag: vx.y.z rejected" 1 "$here/check-tag.sh" vx.y.z x.y.z
expect_exit "check-tag: no argument is a usage error" 3 "$here/check-tag.sh"

# --- package-linux.sh
printf '#!/bin/sh\necho dummy\n' > "$work/dummy-bin"
chmod 644 "$work/dummy-bin" # the packer must set the mode itself
expect_exit "package-linux: runs" 0 "$here/package-linux.sh" "$work/dummy-bin" "$work/out-linux" "pkg-1.2.3-linux-x86_64"
tar -tzvf "$work/out-linux/pkg-1.2.3-linux-x86_64.tar.gz" > "$work/listing" 2>&1
if grep -qE '^-rwxr-xr-x .* pkg-1\.2\.3-linux-x86_64/oh3-studio-manager$' "$work/listing"; then
  pass "package-linux: binary has mode 755 in <name>/"
else fail "package-linux: binary" "$(cat "$work/listing")"; fi
if grep -qE '^-rw-r--r-- .* pkg-1\.2\.3-linux-x86_64/README\.txt$' "$work/listing"; then
  pass "package-linux: README.txt in <name>/"
else fail "package-linux: README" "$(cat "$work/listing")"; fi
expect_exit "package-linux: missing binary" 2 "$here/package-linux.sh" "$work/nope" "$work/o" n

# --- package-macos.sh
expect_exit "package-macos: --app-only builds the bundle" 0 \
  "$here/package-macos.sh" "$work/dummy-bin" 1.2.3-rc.1 "$work/out-mac" pkg-mac --app-only
app="$work/out-mac/OH3 Studio Manager.app"
if [ -x "$app/Contents/MacOS/oh3-studio-manager" ] && [ -d "$app/Contents/Resources" ] && [ -f "$app/Contents/Info.plist" ]; then
  pass "package-macos: bundle layout"
else fail "package-macos: bundle layout" "$(find "$work/out-mac" | head -20)"; fi
if [ ! -e "$work/out-mac/pkg-mac.dmg" ]; then pass "package-macos: --app-only makes no dmg"; else fail "package-macos: --app-only" "dmg exists"; fi
plist="$(python3 -I - "$app/Contents/Info.plist" <<'PY'
import plistlib, sys
with open(sys.argv[1], "rb") as f:
    p = plistlib.load(f)
print(p["CFBundleIdentifier"], p["CFBundleExecutable"], p["CFBundleShortVersionString"], p["CFBundleVersion"],
      p["CFBundlePackageType"], p["LSMinimumSystemVersion"], p["NSHighResolutionCapable"])
PY
)"
if [ "$plist" = "de.oh3-studios.manager oh3-studio-manager 1.2.3 1.2.3 APPL 11.0 True" ]; then
  pass "package-macos: Info.plist values (version 1.2.3 from 1.2.3-rc.1)"
else fail "package-macos: Info.plist" "got '$plist'"; fi
if ! command -v codesign >/dev/null || ! command -v hdiutil >/dev/null; then
  expect_exit "package-macos: without --app-only and without macOS tools exits 2" 2 \
    "$here/package-macos.sh" "$work/dummy-bin" 1.2.3 "$work/out-mac2" pkg-mac
else
  echo "SKIP package-macos: macOS tools present, the missing-tool case cannot run here"
fi
# Retry of hdiutil (it fails sporadically with "Resource busy"): fake codesign/hdiutil first on PATH.
fakebin="$work/fakebin"
mkdir -p "$fakebin"
printf '#!/bin/sh\nexit 0\n' > "$fakebin/codesign"
cat > "$fakebin/hdiutil" <<'FAKE'
#!/bin/sh
# Fails until FAKE_HDIUTIL_FAILS calls were made, counts calls in $FAKE_HDIUTIL_COUNT.
n=$(( $(cat "$FAKE_HDIUTIL_COUNT" 2>/dev/null || echo 0) + 1 ))
echo "$n" > "$FAKE_HDIUTIL_COUNT"
if [ "$n" -le "$FAKE_HDIUTIL_FAILS" ]; then echo "hdiutil: create failed - Resource busy" >&2; exit 16; fi
for last; do :; done
touch "$last"
FAKE
chmod +x "$fakebin/codesign" "$fakebin/hdiutil"
# shellcheck disable=SC2317 # called indirectly through expect_exit
fake_mac() { # <fails> : runs package-macos.sh against the fake tools, with no pause between attempts
  rm -f "$work/hdiutil-count"
  PATH="$fakebin:$PATH" FAKE_HDIUTIL_COUNT="$work/hdiutil-count" FAKE_HDIUTIL_FAILS="$1" HDIUTIL_RETRY_PAUSE=0 \
    "$here/package-macos.sh" "$work/dummy-bin" 1.2.3 "$work/out-mac3" pkg-mac3
}
expect_exit "package-macos: hdiutil busy twice, third attempt succeeds" 0 fake_mac 2
if [ "$(cat "$work/hdiutil-count")" = 3 ] && [ -f "$work/out-mac3/pkg-mac3.dmg" ]; then pass "package-macos: dmg made after 3 attempts"
else fail "package-macos: retry" "calls=$(cat "$work/hdiutil-count"), dmg present: $(ls "$work/out-mac3" 2>&1)"; fi
expect_exit "package-macos: hdiutil always failing gives up with exit 1" 1 fake_mac 99
if [ "$(cat "$work/hdiutil-count")" = 3 ]; then pass "package-macos: gives up after exactly 3 attempts"
else fail "package-macos: attempts" "calls=$(cat "$work/hdiutil-count")"; fi
expect_exit "package-macos: bad version" 3 "$here/package-macos.sh" "$work/dummy-bin" abc "$work/o" n --app-only

echo
if [ "$fails" -eq 0 ]; then echo "test-packaging: OK"; exit 0; fi
echo "test-packaging: $fails FAILED"
exit 1
