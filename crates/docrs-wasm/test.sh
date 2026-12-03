#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)

check() {
  consumer=$(mktemp -d)/consumer
  mkdir "$consumer"
  (cd "$consumer" && npm init -y > /dev/null && npm install --ignore-scripts --no-save "$here/pack/$1-$version.tgz" typescript@5.9.3)
  DOCRS_WASM_PKG="$consumer/node_modules/$1" DOCRS_TSC="$consumer/node_modules/.bin/tsc" \
    node --test "$here/js/test.mjs" "$here/js/$2"
}

check docrs-wasm test-docx.mjs
check pdfrs-wasm test-pdf.mjs
