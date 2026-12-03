#!/bin/sh
set -u
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
open=0
grep -n "TODO(release)" Cargo.toml crates/*/Cargo.toml && open=1
grep -n '"private": true' crates/docrs-wasm/js/package.json crates/docrs-wasm/js/pdf/package.json && open=1
tools/release/changelog.sh "$1" || open=1
[ $open = 0 ] && echo "nothing; ready to publish (RELEASING.md)"
exit $open
