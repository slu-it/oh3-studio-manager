#!/usr/bin/env bash
# test-packaging.sh — tests the packaging scripts with dummy binaries (no cargo build needed, except version.sh).
#
# Usage:
#   test-packaging.sh     runs all cases, prints PASS/FAIL per case
#
# Needs bash, tar, python3, jq and cargo (version.sh). Runs on Linux and macOS (CI runs it on the Linux job only).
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

expect_out_has() { # <case> <substring that must be in $work/out>
  if grep -qF -- "$2" "$work/out"; then pass "$1"; else fail "$1" "output lacks '$2' ($(head -c 200 "$work/out"))"; fi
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
if cmp -s "$app/Contents/Resources/AppIcon.icns" "$here/macos/AppIcon.icns" && [ -s "$here/macos/AppIcon.icns" ]; then
  pass "package-macos: Resources/AppIcon.icns is the checked-in icns"
else fail "package-macos: icns in bundle" "missing or different: $(ls -l "$app/Contents/Resources" 2>&1)"; fi
if [ ! -e "$work/out-mac/pkg-mac.dmg" ]; then pass "package-macos: --app-only makes no dmg"; else fail "package-macos: --app-only" "dmg exists"; fi
plist="$(python3 -I - "$app/Contents/Info.plist" <<'PY'
import plistlib, sys
with open(sys.argv[1], "rb") as f:
    p = plistlib.load(f)
print(p["CFBundleIdentifier"], p["CFBundleExecutable"], p["CFBundleShortVersionString"], p["CFBundleVersion"],
      p["CFBundlePackageType"], p["LSMinimumSystemVersion"], p["NSHighResolutionCapable"], p["CFBundleIconFile"])
PY
)"
if [ "$plist" = "de.oh3-studios.manager oh3-studio-manager 1.2.3 1.2.3 APPL 11.0 True AppIcon" ]; then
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

# --- app icon: the checked-in icns, write-icns.py, make-icons.sh
# The icns is parsed by hand: header, entry lengths, the ten types in order, PNG entries, sizes.
icns_report="$(python3 -I - "$here/macos/AppIcon.icns" "$here/../crates/oh3-app/assets/app-icon.png" <<'PY'
import struct, sys
PNG = b"\x89PNG\r\n\x1a\n"
try:
    data = open(sys.argv[1], "rb").read()
    runtime = open(sys.argv[2], "rb").read()
except OSError as e:
    print("unreadable:", e); sys.exit(1)
errs = []
if data[:4] != b"icns": errs.append("magic")
if len(data) < 8 or struct.unpack(">I", data[4:8])[0] != len(data): errs.append("header length")
pos, entries = 8, []
while pos + 8 <= len(data):
    t = data[pos:pos + 4].decode("ascii", "replace")
    n = struct.unpack(">I", data[pos + 4:pos + 8])[0]
    if n < 8 or pos + n > len(data): errs.append("entry length " + t); break
    entries.append((t, data[pos + 8:pos + n])); pos += n
if pos != len(data): errs.append("entry lengths do not add up")
want = ["icp4", "icp5", "ic07", "ic08", "ic09", "ic10", "ic11", "ic12", "ic13", "ic14"]
if [t for t, _ in entries] != want: errs.append("types %s" % [t for t, _ in entries])
size = lambda b: struct.unpack(">II", b[16:24])
for t, b in entries:
    if not b.startswith(PNG): errs.append(t + " not a PNG")
by = dict(entries)
if "ic10" in by and size(by["ic10"]) != (1024, 1024): errs.append("ic10 size %s" % (size(by["ic10"]),))
if "icp4" in by and size(by["icp4"]) != (16, 16): errs.append("icp4 size %s" % (size(by["icp4"]),))
if by.get("ic09") != runtime: errs.append("ic09 differs from crates/oh3-app/assets/app-icon.png")
print("ok" if not errs else "; ".join(errs))
PY
)"
if [ "$icns_report" = ok ]; then pass "app icon: checked-in icns parses (types, lengths, PNG entries, sizes, ic09 = runtime png)"
else fail "app icon: checked-in icns" "$icns_report"; fi

# write-icns.py: two tiny PNGs round trip byte for byte.
python3 -I - "$work/tiny1.png" "$work/tiny2.png" "$work/expected.icns" <<'PY'
import struct, sys, zlib
def png(w, h, rgba):
    def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    raw = b"".join(b"\x00" + bytes(rgba) * w for _ in range(h))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
a, b = png(1, 1, (1, 2, 3, 4)), png(2, 2, (9, 8, 7, 255))
open(sys.argv[1], "wb").write(a)
open(sys.argv[2], "wb").write(b)
body = b"ic09" + struct.pack(">I", 8 + len(b)) + b + b"icp4" + struct.pack(">I", 8 + len(a)) + a
open(sys.argv[3], "wb").write(b"icns" + struct.pack(">I", 8 + len(body)) + body)
PY
expect_exit "write-icns: two entries" 0 python3 -I "$here/icon/write-icns.py" "$work/got.icns" "ic09=$work/tiny2.png" "icp4=$work/tiny1.png"
if cmp -s "$work/got.icns" "$work/expected.icns"; then pass "write-icns: bytes are icns header + entries in argument order, PNGs unchanged"
else fail "write-icns: round trip" "got differs from expected ($(wc -c < "$work/got.icns" 2>&1) bytes)"; fi
printf 'not a png at all' > "$work/fake.png"
expect_exit "write-icns: a non-PNG input is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "ic09=$work/fake.png"
expect_exit "write-icns: a 3-char type is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "ic0=$work/tiny1.png"
expect_exit "write-icns: a 5-char type is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "ic099=$work/tiny1.png"
expect_exit "write-icns: a non-ASCII type is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "icé9=$work/tiny1.png"
expect_exit "write-icns: no entries is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns"
expect_exit "write-icns: an entry without = is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "$work/tiny1.png"
expect_out_has "write-icns: the message says what form an entry has" "<TYPE>=<png path>"
expect_exit "write-icns: a PNG path that does not exist fails with a message" 3 python3 -I "$here/icon/write-icns.py" "$work/bad.icns" "ic09=$work/nope.png"
expect_exit "write-icns: an output path that cannot be opened is a usage error" 3 python3 -I "$here/icon/write-icns.py" "$work/no-such-dir/x.icns" "ic09=$work/tiny1.png"
expect_out_has "write-icns: the message says it cannot write the output path" "write-icns: cannot write"
if [ ! -e "$work/bad.icns" ]; then pass "write-icns: rejected input writes no file"; else fail "write-icns: rejected input" "bad.icns exists"; fi

# make-icons.sh: usage error, and the tool check runs before anything is written (PATH holds only the tools the script needs before its tool check).
expect_exit "make-icons: an argument is a usage error" 3 "$here/icon/make-icons.sh" x
nortsvg="$work/nortsvg"
mkdir -p "$nortsvg"
for tool in bash dirname; do ln -s "$(command -v "$tool")" "$nortsvg/$tool"; done
# shellcheck disable=SC2317 # called indirectly through expect_exit
make_icons_without_rsvg() { PATH="$nortsvg" "$(command -v bash)" "$here/icon/make-icons.sh"; }
expect_exit "make-icons: rsvg-convert missing exits 2" 2 make_icons_without_rsvg
if grep -q 'rsvg-convert' "$work/out" && grep -q 'librsvg' "$work/out"; then pass "make-icons: message names the tool and its packages"
else fail "make-icons: message" "$(head -c 200 "$work/out")"; fi

echo
if [ "$fails" -eq 0 ]; then echo "test-packaging: OK"; exit 0; fi
echo "test-packaging: $fails FAILED"
exit 1
