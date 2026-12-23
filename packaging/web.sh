#!/usr/bin/env bash
set -euo pipefail
# Enable SIMD for the browser engine only. Guest cartridges still target plain WASM.
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} -Ctarget-feature=+simd128" \
  cargo build --locked --release --lib --target wasm32-unknown-unknown
mkdir -p target/site
npm ci --ignore-scripts --no-audit --no-fund
npm run compiler
cp target/compiler.mjs target/site/compiler.js
cp web/{index.html,projects.js,app.webmanifest,offline.js} target/site/
cp packaging/voxamatic.svg target/site/icon.svg
wasm-bindgen --target web --out-dir target/site target/wasm32-unknown-unknown/release/voxamatic.wasm
# Keep the loader and module from different deployments out of the same cache entry.
rev=$(sha256sum target/site/voxamatic{.js,_bg.wasm} target/site/{compiler.js,index.html,projects.js,offline.js,app.webmanifest,icon.svg} | sha256sum | cut -c1-16)
sed -i "s|compiler.js\"|compiler.js?v=$rev\"|g" target/site/index.html
sed -i "s|voxamatic.js\"|voxamatic.js?v=$rev\"|g" target/site/index.html
sed -i "s|voxamatic_bg.wasm'|voxamatic_bg.wasm?v=$rev'|g" target/site/voxamatic.js

sed -i "s|projects.js\"|projects.js?v=$rev\"|g" target/site/index.html
sed -i "s/BUILD_HASH/$rev/g" target/site/offline.js
