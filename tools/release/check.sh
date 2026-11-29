#!/bin/sh
# Everything a release needs, short of publishing:
#   tools/release/check.sh [--allow-dirty]
# Ends with what is still open (TODO(release) markers, npm "private");
# publishing itself is in RELEASING.md.
set -e
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
dirty=""
[ "$1" = "--allow-dirty" ] && dirty="--allow-dirty"

step() { printf '\n== %s\n' "$1"; }

step "version"
version=$(tools/release/version.sh)
echo "$version"
grep -q "^## $version" CHANGELOG.md || { echo "CHANGELOG.md has no $version section"; exit 1; }

step "format, lint, tests"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --quiet

step "minimum Rust version"
msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
RUSTUP_AUTO_INSTALL=0 cargo "+$msrv" check --locked --quiet -p docrs -p docrs-cli --all-features \
  || { echo "needs Rust $msrv: rustup toolchain install $msrv --profile minimal"; exit 1; }
echo "checks with $msrv"

step "crates.io (dry run)"
cargo publish --dry-run $dirty -p docrs -p docrs-cli

step "command line"
shown=$(./target/debug/docrs --version)
echo "$shown"
[ "$shown" = "docrs $version" ]

step "npm packages"
crates/docrs-wasm/build.sh --pack > /dev/null
crates/docrs-wasm/test.sh
for package in docrs-wasm pdfrs-wasm; do
  tarball="crates/docrs-wasm/pack/$package-$version.tgz"
  ls -l "$tarball"
  shasum -a 256 "$tarball"
done

step "open before publishing"
tools/release/ready.sh "$version" || true
