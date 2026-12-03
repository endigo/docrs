#!/bin/sh
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
dependency=$(sed -n 's/^docrs = .*version = "\([^"]*\)".*/\1/p' "$root/Cargo.toml")
[ "$dependency" = "$version" ] || { echo "Cargo.toml: workspace version $version, library dependency $dependency" >&2; exit 1; }
[ -z "$1" ] || [ "$1" = "v$version" ] || { echo "tag $1 is not v$version" >&2; exit 1; }
echo "$version"
