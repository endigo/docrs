#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)
app=$(mktemp -d)/smoke
cp -R "$here/smoke" "$app"
cd "$app"
npm ci --no-audit --no-fund
npm install --no-audit --no-fund \
  "$here/pack/docrs-wasm-$version.tgz" "$here/pack/pdfrs-wasm-$version.tgz"

if [ "$(node -p 'process.versions.node.split(".")[0] >= 22')" = true ]; then
  npx tsdown src/index.ts --format esm --out-dir dist
  node dist/index.*js
  npx vitest run
fi

npx next build > build.log 2>&1 || { cat build.log >&2; exit 1; }
cat build.log
grep -q Turbopack build.log
if find .next -name '*.wasm' | grep -q .; then
  echo "the .wasm was copied into .next instead of loaded from node_modules" >&2
  exit 1
fi
port=3917
npx next start -p "$port" > server.log 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null' EXIT
for _ in $(seq 60); do
  curl -sf "http://localhost:$port/api/docx" > /dev/null 2>&1 && break
  sleep 1
done
for route in docx pdf; do
  body=$(curl -sf "http://localhost:$port/api/$route") || { cat server.log >&2; exit 1; }
  echo "$route: $body"
  case "$body" in *'"zip":true'*) ;; *) echo "$route failed" >&2; exit 1 ;; esac
done
