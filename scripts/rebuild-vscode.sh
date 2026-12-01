#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."

cargo build --locked --release --bin ravel --target-dir target
sh scripts/package-vscode.sh target/ravel-language.vsix
code --install-extension ./target/ravel-language.vsix --force
