# Ravel

Ravel is a small programming language with exact integers, composable text patterns, and a standard library written in Ravel. Use the same pattern to parse input, match a value, or select items from a collection. Programs run locally or in the browser with the same Rust compiler and Ravel standard library.

**[IDE](https://yabalaban.github.io/ravel-lang/ide.html) · [Try Ravel in your browser](https://yabalaban.github.io/ravel-lang/) · [Tour](https://yabalaban.github.io/ravel-lang/tour.html) · [Features](https://yabalaban.github.io/ravel-lang/features.html) · [Examples](https://yabalaban.github.io/ravel-lang/examples.html) · [Specification](SPEC.md) · [Library reference](https://yabalaban.github.io/ravel-lang/library.html)**

```rl
let depths = #resource("depths.txt").parse { lines { int } }
let rises = { xs => count (a, b) in xs.adjacent_pairs() where a < b }

part 1 = rises(depths)
part 2 = rises(depths.windows(3).map(sum))
```

## Modules and output

Module declarations are public by default. Use `local` for helpers. A plain import brings names into one file, and `export import` forwards selected names to other modules. Imported variables reflect updates made by the owner and are read-only in the importing module.

```rl
local let unit = "m"
let distances = set([750, 500, 750])

part 1 = distances
part 2 = distances.map { "\($0) \(unit)" }
```

The first answer is a list of integers in insertion order. The second contains the labels `750 m` and `500 m`. Define `encode()`, `display()` and `debug()` on your own type to control structured results, interpolation and explicit diagnostic text. [Run the two-file example](https://yabalaban.github.io/ravel-lang/index.html?example=tour-output#playground) · [Read the source](site/tour/output)

When migrating existing code, mark formerly private declarations `local` and rename any identifier called `local`. The host now receives sets as lists, grids as lists of rows and ranges as records. [JSON migration examples](docs/embedding.md#migrating-part-results)

## Run the examples

For syntax highlighting and completions in desktop VS Code, download [Ravel for VS Code](https://yabalaban.github.io/ravel-lang/ravel-language.vsix) and choose **Extensions: Install from VSIX…** in the Command Palette. Open a folder with `.rl` files, then type `import { bfs } from "std/graph/` to complete the module path. [Extension guide](editors/vscode/README.md) · [Library source guide](std/README.md)

Use `print(value)` to see intermediate values in the terminal as the program runs. Each call formats its argument with `display` and writes a line to stderr.

In the VS Code integrated terminal, run `target/release/ravel run examples/depths/main.rl` from the checkout, or use the absolute path to the binary in another workspace.

When developing locally, run `./scripts/rebuild-vscode.sh` from the repo root to rebuild `target/release/ravel` and reinstall the matching extension. The script uses the Rust setup below, Node.js with `npx`, and the VS Code `code` command.

Install a stable Rust toolchain with rustup. The native compiler links a freestanding WebAssembly runtime into the programs it builds, so it needs the Wasm target even when building on a native host.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --bin ravel
target/release/ravel run examples/depths/main.rl
target/release/ravel run examples/assembly/main.rl
target/release/ravel run examples/maze/main.rl
target/release/ravel build examples/maze/main.rl -o maze.wasm
```

Each fixture directory contains source, sample data where needed, and expected answers. [Metered billing](examples/metered-billing) defines public syntax in a separate module. [Run-length packets](examples/packet-stream) implements an iterator for a generic stream. The assembly example imports its text pattern from a second module. The maze searches over position **and** direction, then counts tiles on any cheapest route. Read either traversal in Ravel. [Breadth-first search](std/graph/bfs.rl) · [Dijkstra’s algorithm](std/graph/dijkstra.rl)

`run` prints ordered, tagged JSON answers. A language failure exits with status 1 and writes a diagnostic to stderr. `build` only reads source files. A host supplies puzzle input when running the resulting module.

## Embed or contribute

- [Standard library layers and extension examples](std/README.md)
- [Embedding Ravel](docs/embedding.md)
- [Specification and conformance requirements](SPEC.md)
- [Release verification](ROADMAP.md)
- [Ravel Evolution · proposals and decisions](evolution/README.md)

The project welcomes small programs that expose a difference between a language rule and an implementation. Include the source, input, expected result or diagnostic, and the target you used.
