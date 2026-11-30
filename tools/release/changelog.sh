#!/bin/sh
# Exit 1 unless CHANGELOG.md has a dated section for the version,
# "## VERSION (YYYY-MM-DD)", which the release notes are cut from
# (.github/workflows/release.yml):  tools/release/changelog.sh VERSION
set -u
root=$(cd "$(dirname "$0")/../.." && pwd)
version=${1:?usage: tools/release/changelog.sh VERSION}
escaped=$(printf '%s' "$version" | sed 's/[.]/\\./g')
grep -Eq "^## $escaped \([0-9]{4}-[0-9]{2}-[0-9]{2}\)$" "$root/CHANGELOG.md" \
  || { echo "CHANGELOG.md: no dated section '## $version (YYYY-MM-DD)'"; exit 1; }
