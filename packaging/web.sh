#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --release --lib --target wasm32-unknown-unknown
mkdir -p target/site
cp web/index.html target/site/
wasm-bindgen --target web --out-dir target/site target/wasm32-unknown-unknown/release/voxamatic.wasm
# Keep the loader and module from different deployments out of the same cache entry.
rev=$(sha256sum target/site/voxamatic{.js,_bg.wasm} | sha256sum | cut -c1-16)
sed -i "s|voxamatic.js\"|voxamatic.js?v=$rev\"|g" target/site/index.html
sed -i "s|voxamatic_bg.wasm'|voxamatic_bg.wasm?v=$rev'|g" target/site/voxamatic.js
