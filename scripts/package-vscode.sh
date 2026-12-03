#!/usr/bin/env sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
target=${1:?Pass the output .vsix path}
case "$target" in /*) ;; *) target="$PWD/$target" ;; esac
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "$root"/editors/vscode/* "$stage/"
cp "$root/ide/completion.mjs" "$root/ide/tokens.mjs" "$stage/"
cd "$root"
node scripts/stdlib.mjs "$stage/stdlib.json"
node scripts/vscode-grammar.mjs "$stage/ravel.tmLanguage.json"
cd "$stage"
npx --yes --package=@vscode/vsce@3.6.2 -- vsce package --no-dependencies --skip-license --out "$target"
