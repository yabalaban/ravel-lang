# Release verification

For the native checkpoint, run `cargo test --offline --locked --workspace`, then `cargo build --offline --locked --release --bin ravel` and `RAVEL_BIN=target/release/ravel node scripts/check-conformance.mjs --native`. Append a case filter such as `Methods` to run one group.


From the repository root, use a stable Rust toolchain with the `wasm32-unknown-unknown` target, Node.js 22 or newer, Chromium, Python 3 and Pandoc.

```sh
rustup target add wasm32-unknown-unknown
scripts/release-check.sh
```

Set `RAVEL_CHROME` to a Chrome or Chromium executable if it is outside your PATH. On macOS this can be `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`. Run `python3 -m http.server --directory _site` to open the resulting documentation site locally.

## What the gate exercises

1. Rust unit and integration tests cover syntax, static typing, binding effects, input recognition, source and data spans, storage, and graph algorithms.
2. The native CLI runs programs and emits independent Wasm executables. The ABI tests instantiate those executables with zero imports and compare their output with fixture answers.
3. The differential suite compiles source bundles inside Chromium with the network disabled. It runs the resulting executables, compares them with native runs and native-built modules, and validates positive and negative outcomes against an independent expectation.
4. Seeded cases compare exact Ravel arithmetic expressions against a JavaScript BigInt oracle, and weighted shortest paths and optimal-state unions against a Bellman–Ford oracle.
5. The Pages workflow exercises the IDE and playground in Chromium, checks the runnable tour and all published library sources, and packages the VS Code extension before deployment. The local browser checks are `python3 scripts/check-ide.py` and `python3 scripts/check-playground.py` after the release gate builds the site.

The [conformance table](SPEC.md#11-conformance) defines the current development contract. The [test projects](scripts/conformance/projects.mjs) specify executable inputs and expected observations. See the [release notes](docs/releases/v0.1.0.md) for the recorded run.

## Following releases

For module and output changes, keep the [Tour](site/tour.md), [editor tests](scripts/check-completion.mjs) and [host migration guide](docs/embedding.md#migrating-part-results) in sync. Rebuild the VS Code extension with `sh scripts/package-vscode.sh target/ravel-language.vsix` so that the grammar and completion provider ship with the same library sources.
