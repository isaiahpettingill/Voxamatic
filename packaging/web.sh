#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --release --lib --target wasm32-unknown-unknown
mkdir -p target/site
cp web/index.html target/site/
wasm-bindgen --target web --out-dir target/site target/wasm32-unknown-unknown/release/voxamatic.wasm
