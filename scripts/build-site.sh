#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --lib --target wasm32-unknown-unknown
python3 site/build.py
cp target/wasm32-unknown-unknown/release/ravel_lang.wasm _site/ravelc.wasm
cp std/prelude.rl web/compiler.mjs web/demo-worker.mjs _site/
