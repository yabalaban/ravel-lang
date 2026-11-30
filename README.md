# Ravel

Ravel is a small, sequential programming language for solving puzzles. A grammar can turn a line of text into a value, then serve as a pattern in another program. The same source and inputs target a native CLI and a WebAssembly browser host.

**Implementation status:** integer bootstrap in Rust. Run immutable integer bindings, parentheses, addition, subtraction, multiplication and numbered part answers. Compilation folds closed expressions and emits an executable Wasm module with no imports. The compiler also builds for wasm32. The depth, assembly and maze examples remain v0.1.0 conformance targets.

```sh
cargo test
cargo run -- run examples/integers/main.rl
cargo run -- build examples/integers/main.rl -o integers.wasm
```

- [Language specification](SPEC.md)
- [Getting started](site/guide.md)
- [Example programs and fixtures](examples/)
- [Implementation roadmap](ROADMAP.md)

## Documentation site

Install Pandoc and Python 3, run `rustup target add wasm32-unknown-unknown`, then run `scripts/build-site.sh` then `python3 -m http.server --directory _site`. For deployment, select GitHub Actions as the repository's Pages source. The Pages workflow builds the site on pull requests and deploys a successful main branch build.

## Contributing

Propose a language change with a small program, its intended value or diagnostic, and the spec section it affects. Include a fixture when changing observable behavior. Keep CLI and browser behavior aligned.
