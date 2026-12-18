#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ $# -ne 2 ]; then
  echo "usage: demo/build.sh <pdfrs-wasm package directory> <output directory>" >&2
  exit 2
fi
pkg=$(cd "$1" && pwd)
out=$2
for file in index.js docrs.js docrs_bg.wasm LICENSE NOTICE.md; do
  [ -f "$pkg/$file" ] || { echo "$pkg has no $file: build it with crates/docrs-wasm/build.sh --pdf-only" >&2; exit 1; }
done
grep -q 'from "./runtime.js";' "$pkg/index.js" || { echo "$pkg/index.js does not import ./runtime.js" >&2; exit 1; }

rm -rf "$out"
mkdir -p "$out/pdfrs"
cp "$here/index.html" "$here/style.css" "$here/tokens.css" "$here/base.css" "$here/app.js" "$here/worker.js" "$out/"
cp "$pkg/docrs.js" "$pkg/docrs_bg.wasm" "$pkg/LICENSE" "$pkg/NOTICE.md" "$out/pdfrs/"
cp "$here/runtime.js" "$out/pdfrs/runtime.js"

id=$(cat "$out"/*.* "$out"/pdfrs/* "$pkg/index.js" | node -e '
  const hash = require("node:crypto").createHash("sha256");
  process.stdin.on("data", (chunk) => hash.update(chunk));
  process.stdin.on("end", () => console.log(hash.digest("hex").slice(0, 12)));')
sed "s#from \"./runtime.js\";#from \"./runtime.js?v=$id\";#" "$pkg/index.js" > "$out/pdfrs/index.js"
sed "s#%BUILD%#$id#g" "$here/index.html" > "$out/index.html"
sed "s#\"./tokens.css\"#\"./tokens.css?v=$id\"#; s#\"./base.css\"#\"./base.css?v=$id\"#" "$here/style.css" > "$out/style.css"
echo "demo built in $out ($id)"
