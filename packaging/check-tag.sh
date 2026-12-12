#!/usr/bin/env bash
# check-tag.sh — release validation: strict semver with "v" prefix, and equal to the workspace version.
#
# Usage:
#   check-tag.sh <tag> [expected-version]
#       <tag>               e.g. v0.1.0 or v1.2.3-rc.1
#       [expected-version]  version to compare with instead of the workspace version (for tests only)
#   Prints "version=<tag without v>" and "prerelease=true|false" (suitable for $GITHUB_OUTPUT) on success;
#   errors go to stderr.
#
# Exit codes: 0 ok, 1 tag is not strict semver with "v" prefix, 2 tag differs from the version, 3 usage error.

set -u
{ [ "$#" -eq 1 ] || [ "$#" -eq 2 ]; } || { sed -n '2,12p' "$0"; exit 3; }
tag="$1"
# Pre-release identifiers: numeric ones without leading zero, or alphanumeric ones containing a letter or "-".
id='(0|[1-9][0-9]*|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)'
re="^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-${id}(\.${id})*)?\$"
if ! [[ "$tag" =~ $re ]]; then
  echo "check-tag: '$tag' is not strict semver with a v prefix (vX.Y.Z or vX.Y.Z-pre.1)" >&2
  exit 1
fi
version="${tag#v}"
expected="${2:-}"
if [ -z "$expected" ]; then
  expected="$("$(dirname "$0")/version.sh")" || { echo "check-tag: cannot read workspace version" >&2; exit 1; }
fi
if [ "$version" != "$expected" ]; then
  echo "check-tag: tag version '$version' differs from workspace version '$expected'" >&2
  exit 2
fi
echo "version=$version"
case "$version" in *-*) echo "prerelease=true" ;; *) echo "prerelease=false" ;; esac
