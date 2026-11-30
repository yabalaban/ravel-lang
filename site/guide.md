# Getting started

Ravel programs live in `.rl` files. A program reads named resources, computes values and reports answers through numbered `part` declarations. The [playground](index.html#playground) includes editable programs, sample inputs and a compiler that runs in your browser.

For a hands-on introduction, [take the tour](tour.html). To look up grammars, patterns, collections or graph search, open [Language features](features.html).

## Run your first puzzle

Open [Depth readings in the playground](index.html?example=depths#playground) and click **Run**. Part 1 counts the rises in `3, 1, 4, 2, 7`. Compare each reading to the previous one and you get two rises, from 1 to 4 and from 2 to 7. Part 2 sums each window of three readings and counts one rise, from 7 to 13.

```rl
let depths = #resource("depths.txt").parse { lines { int } }
let rises = xs => count (a, b) in xs.adjacent_pairs() where a < b
part 1 = rises(depths)
part 2 = rises(depths.windows(3).map(sum))
```

Select the `depths.txt` tab, replace the sample with your own newline-separated readings, then run again. **Load input…** reads a local UTF-8 file into the selected input slot. Press **Ctrl+Enter** or **⌘+Enter** to run from the editor. **Stop** terminates the current run.

## Run locally

For a ready-to-run CLI, download the archive for your operating system from [Ravel releases](https://github.com/yabalaban/ravel-lang/releases/latest). Extract it, save your Ravel code as `main.rl`, and put any input files it reads beside it. From the directory containing the executable and your program, run `./ravel run main.rl` on macOS or Linux, or `.\ravel.exe run main.rl` in Windows PowerShell.

To build from source and run the sample programs in the repository, install the Rust WebAssembly target. The build uses that target to link the standalone runtime included in compiled programs.

```sh
git clone https://github.com/yabalaban/ravel-lang.git
cd ravel-lang
rustup target add wasm32-unknown-unknown
cargo run --locked -- run examples/depths/main.rl
```

The CLI prints JSON. Integer values use decimal strings so every host preserves their full precision.

```json
{"parts":[{"label":"1","value":{"Int":"2"}},{"label":"2","value":{"Int":"1"}}]}
```

Build the same entry into an executable Wasm module with `cargo run --locked -- build examples/depths/main.rl -o depths.wasm`. The output includes the program and runtime. The host supplies the text of `depths.txt` on each run. See [the executable ABI](spec.html#10-required-webassembly-target) for the request and response formats.

## Capture structured input

A grammar describes one or more ways to recognize text. A quoted literal consumes the exact characters between its quotes. `int` captures a signed decimal integer. Name the captures and the grammar returns a record.

```rl
let point = grammar { x=int "," y=int; }
let segment = grammar { start=point " -> " end=point; }
let path = "01,2 -> -3,4".parse { segment }
part 1 = path.end.x - path.start.x
```

This program returns `-4`. A whole-input parse of `1,2oops` with `point` fails at column 4. Parsing a resource attaches its path, excerpt and expected input to the diagnostic.

| Input shape | Grammar body | Captured value |
|---|---|---|
| One pair on each line | `lines { point }` | List of point records |
| Comma-delimited integers | `sep(",") { int }` | List of integers |
| Space-separated identifiers on one line | `words { ident }` | List of text values |
| Groups of readings separated by blank lines | `sections { lines { int } }` | List of integer lists |
| Characters of every line | `lines { chars }` | List of character lists |

`text.scan { seq }` collects nonoverlapping prefix matches. For example, `"x=4 y=-7".scan { int }` gives `[4, -7]`. A repeated grammar must consume input each time it succeeds.

## Reuse a grammar in a match

Patterns can call the same grammar on text. Arms run in order. Each grammar rule and match arm ends with a semicolon, including the last one.

```rl
let point = grammar { x=int "," y=int; }
let coordinate_sum = match {
    point(p) => p.x + p.y;
}

part 1 = coordinate_sum("01,2")
```

This returns 3. If the argument does not match `point`, the call fails at the match with the offending subject. Add `_ => 0;` when a fallback is part of the algorithm. A failure inside the chosen arm propagates to the caller.

## Work with state

Bind an immutable value with `let`. Use `var` for a binding you want to update. A missing map key fails on lookup. A default supplies a value only when the key is absent. Reading with a default leaves the map unchanged. Updating with a default inserts the key on a miss.

```rl
var visits: Map<Text, Int> = {}
for name in ["north", "east", "north"] {
    visits[name, default: 0] += 1
}
part 1 = visits["north"]
```

Part 1 returns 2. Assigning a collection to another binding gives a logical copy. A closure that refers to a `var` sees its value at call time.

## Split a program into files

Put a reusable grammar in `geometry.rl` and export its name.

```rl
export let point = grammar { x=int "," y=int; }
```

Import it from the entry module.

```rl
import { point } from "./geometry.rl"

let points = #resource("points.txt").parse { lines { point } }
part 1 = points.to_set().len()
```

Imports and resource paths resolve relative to their declaring file. The CLI uses the entry file’s directory as the project root by default. Pass `--root DIR` for a larger project containing that entry. The [assembly example](examples.html#assembly) shares a grammar and two variant types between modules.

## Choose a graph search

Use `graph` for undirected edges and `digraph` for directed edges. For unit-cost moves, breadth-first search records shortest distances and paths. The [station example](examples.html#transfers) builds a stored graph and queries a route.

When the cost depends on how you arrived at a tile, include that history in the state. The [maze example](examples.html#maze) uses a pair of position and facing. A quarter turn costs 1000, while a step forward costs 1. The `moves` function yields weighted edges for legal actions. Dijkstra keeps equally cheap predecessors, so the solution can count every position on at least one shortest path.

```rl
let routes = dijkstra((start, East), moves, goal: at_exit)
part 1 = routes.cost
part 2 = routes.states_on_any_best_path().count_distinct_by { (pos, _) => pos }
```

## Run emitted Wasm in JavaScript

The repository ships a small adapter in `web/compiler.mjs`. Pass an executable produced by the CLI and a dictionary of runtime resource strings. Each call creates a fresh instance. In Node, this example uses the `depths.wasm` built above.

```js
import {readFile} from 'node:fs/promises';
import {run} from './web/compiler.mjs';

const bytes = await readFile('depths.wasm');
const result = await run(bytes, {'depths.txt': '1\n3\n2\n4\n'});
console.log(result);
```

To compile in the browser, call `compile(compiler, entry, sources, library)` from the same adapter. `compiler` is the loaded compiler Wasm module. `sources` maps project paths to source, and `library` maps the release’s `std/` paths to their source. On success, `result.module` holds the executable bytes. A language diagnostic is available as `result.error` on failure.

The [embedding guide](embedding.html) includes a browser host example and the native debugger interface.
