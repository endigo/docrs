#!/bin/sh
# Build both npm packages from this crate: docrs-wasm (DOCX) into
# crates/docrs-wasm/pkg and pdfrs-wasm (DOCX and PDF, feature `pdf`) into
# crates/docrs-wasm/pkg-pdf:
#   crates/docrs-wasm/build.sh [--pack]
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli at the
# version Cargo.lock pins. --pack also runs `npm pack` into
# crates/docrs-wasm/pack: each tarball installs exactly what npm would serve.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
bindgen=$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"/\1/p;}' "$root/Cargo.lock")
case "$(wasm-bindgen --version 2>/dev/null)" in
  "wasm-bindgen $bindgen"*) ;;
  *) echo "needs wasm-bindgen-cli $bindgen: cargo install wasm-bindgen-cli --version $bindgen --locked" >&2; exit 1 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
pack=$1

# package OUT JS PROFILE CARGO_FLAGS BINDGEN_FLAGS
package() {
  out=$1 js=$2 profile=$3
  cargo build --manifest-path "$root/Cargo.toml" --locked --profile "$profile" -p docrs-wasm \
    --target wasm32-unknown-unknown $4
  rm -rf "$out"
  wasm-bindgen --target nodejs $5 --out-dir "$out" --out-name docrs \
    "$root/target/wasm32-unknown-unknown/$profile/docrs_wasm.wasm"
  node -e 'const [src, out, version] = process.argv.slice(1); const p = require(src);
    require("fs").writeFileSync(out, JSON.stringify({ name: p.name, version, ...p }, null, 2) + "\n");' \
    "$js/package.json" "$out/package.json" "$version"
  { printf '%s\n' \
      '// An ES module only, from 1.2.0: import it, or require() it from CommonJS' \
      '// on Node.js 20.19+ within 20.x, or 22.12+. The default export holds the named exports.' \
      && cat "$out/docrs.d.ts" \
      && printf '%s\n' \
      'declare const _default: Omit<typeof import("./docrs.js"), "default">;' \
      'export default _default;'; } > "$out/docrs.d.ts.new"
  mv "$out/docrs.d.ts.new" "$out/docrs.d.ts"
  cp "$here/js/runtime.js" "$js/index.js" "$js/README.md" "$root/LICENSE" "$root/NOTICE.md" "$out/"
  if [ "$pack" = "--pack" ]; then
    mkdir -p "$here/pack"
    (cd "$out" && npm pack --silent --pack-destination "$here/pack")
  fi
}

# The name section only names functions in stack traces; panic messages keep
# their text without it.
package "$here/pkg" "$here/js" wasm --no-default-features --remove-name-section
package "$here/pkg-pdf" "$here/js/pdf" wasm-pdf "--features pdf" --remove-name-section
