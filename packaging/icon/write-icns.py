#!/usr/bin/env python3
"""write-icns.py: writes an icns file whose entries are PNGs (stdlib only, no metadata, no timestamps).

Usage:
    write-icns.py <out.icns> <TYPE>=<png path> ...

Each TYPE is a 4-character ASCII icns type (icp4, ic09, ic10, ...). The entries are written in argument order, the
PNG bytes unchanged: "icns" + big-endian u32 file length, then per entry the type, a big-endian u32 length (8 + data
length) and the data.

Exit codes: 0 ok, 3 usage error (bad type, not a PNG, unreadable file, no entries); nothing is written then.
"""
import struct
import sys

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def fail(message):
    print("write-icns: " + message, file=sys.stderr)
    sys.exit(3)


def entry(arg):
    kind, sep, path = arg.partition("=")
    if not sep:
        fail("'%s' is not <TYPE>=<png path>" % arg)
    if len(kind) != 4 or not kind.isascii():
        fail("type '%s' is not 4 ASCII characters" % kind)
    try:
        with open(path, "rb") as f:
            data = f.read()
    except OSError as e:
        fail("cannot read '%s': %s" % (path, e.strerror))
    if not data.startswith(PNG_SIGNATURE):
        fail("'%s' is not a PNG" % path)
    return kind.encode("ascii") + struct.pack(">I", 8 + len(data)) + data


def main(argv):
    if len(argv) < 3:
        fail("usage: write-icns.py <out.icns> <TYPE>=<png path> ...")
    body = b"".join(entry(arg) for arg in argv[2:])
    try:
        with open(argv[1], "wb") as f:
            f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)
    except OSError as e:
        fail("cannot write '%s': %s" % (argv[1], e.strerror))


main(sys.argv)
