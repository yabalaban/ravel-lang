## Run the Rust bootstrap

Run `cargo run -- run examples/integers/main.rl` to see two exact integer answers. To emit a standalone module, run `cargo run -- build examples/integers/main.rl -o integers.wasm`. The documentation home page builds and executes this subset in your browser.

The rest of the guide describes the specified v0.1.0 language.

## Start with a resource

Save your source as `main.rl` and a UTF-8 input file beside it. The following program counts distinct integer readings. With three lines containing `07`, `2`, and `7`, it returns **2**.

```rl
let readings = #resource("readings.txt").parse {
    lines { int }
}

part 1 = readings.to_set().len()
```

The resource expression gives the program a named input. A native host can supply the file from disk. A browser host can supply the same text from an input slot. A malformed line fails at the offending input.

## Describe a format once

A grammar can capture a record, compose smaller grammars, and act as a pattern. Each rule ends in a semicolon. The point rule below turns `01,2` into the record `{ x: 1, y: 2 }`.

```rl
let point = grammar { x=int "," y=int; }
let segment = grammar { point " -> " point; }
```

A segment produces a pair of points. The spaces in the quoted arrow are part of the format. An input such as `1,2 -> 3,4x` fails a whole-input parse at the trailing character.

## Select a rule

`match` tests arms in source order and executes the first one that matches. An explicit wildcard handles other values. If every arm declines, execution stops with the input value and the match location.

```rl
let classify = match {
    point(_) => "point";
    int(_)   => "integer";
    _        => "other";
}
```

## Split a program into files

Put a reusable grammar in `geometry.rl` and export the binding.

```rl
export let point = grammar { x=int "," y=int; }
```

Import it from the entry module. Named fields and types follow the grammar across the module boundary.

```rl
import { point } from "./geometry.rl"

let points = #resource("points.txt").parse { lines { point } }
part 1 = points.to_set().len()
```

The compiler receives the entry module, project modules and versioned standard-library source. User programs run sequentially with host-supplied input. Native and WebAssembly targets share the same language semantics.
