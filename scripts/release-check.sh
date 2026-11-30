#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
cargo test --locked --workspace
cargo build --locked --bin ravel
scripts/build-site.sh
node scripts/check-bootstrap.mjs
node scripts/check-completion.mjs
artifacts=$(mktemp -d)
trap 'rm -rf "$artifacts"' EXIT
for example in depths assembly maze; do
    target/debug/ravel build "examples/$example/main.rl" -o "$artifacts/$example.wasm"
done
node scripts/check-wasm.mjs "$artifacts"
node scripts/check-conformance.mjs
