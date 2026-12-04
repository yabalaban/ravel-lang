# Embedding Ravel

Ravel separates compilation from a run. Compilation takes an entry path and two source maps. The host supplies a fresh resource map for each execution. All three maps use case-sensitive UTF-8 paths with slash separators. Put user modules in the project map and the trusted, versioned standard library under `std/` in the library map.

Use the complete bundled standard library for the normal language surface. The prelude re-exports syntax as well as functions and types. A custom library declares raw runtime bindings in `std/core/intrinsics.rl` and parser fragment bindings in `std/core/fragments.rl`. Only core modules may import the intrinsic module. A core wrapper may publish its own function or an opaque type, but re-exporting a raw operation is a compile-time module error. The native CLI and browser bundle include the same source files. Hosts providing a custom library choose which forms to expose, including pattern and match, graph literals, the parse and scan suffixes, and pattern terms such as `lines` and `sep`.

## Supply the standard library

Preserve each module’s full path when loading the library map. For example, the graph declaration is `std/graph/graph.rl`, and BFS lives in `std/graph/bfs.rl`. A replacement library that supports text literals supplies the opaque `Text` type in `std/core/text.rl`. Ship the compiler and `stdlib.json` from the same build.

The ABI encodes a text result as `{"Text":"oak"}`. For nominal variants the declaring path is part of the result. Hosts matching qualified names should use `std/core/option.rl::Option` and `std/core/result.rl::Result`. For example, `North` carries the type name `std/grid/direction.rl::Direction`. [Standard library source guide](../std/README.md)

### Migrating part results

The Wasm entry points are unchanged. Update JSON consumers that read the former `Set`, `Grid` and `Range` tags. The same rules apply to nested values and to copies of the library in a project.

| Expression | Encoded value |
|---|---|
| `set([2, 2, 1])` | `{"List":[{"Int":"2"},{"Int":"1"}]}` |
| `[[3]].grid()` | `{"List":[{"List":[{"Int":"3"}]}]}` |
| `1..3` | `{"Record":{"type":null,"fields":{"start":{"Int":"1"},"end":{"Int":"3"}}}}` |

A type owner can provide a read-only `encode()` method in Ravel. The host receives its recursively encoded result. Return `display(value)` from a part to select a human-readable Text answer. Automatic debugger snapshots inspect bounded previews and never execute user formatting methods.

## JavaScript

Build the browser compiler with `cargo build --locked --lib --release --target wasm32-unknown-unknown`. Use the resulting `ravel_lang.wasm` with [compiler.mjs](../web/compiler.mjs). The documentation build serves these files as `ravelc.wasm` and `compiler.mjs`. After fetching the assets, the following operations work offline.

```js
import {compile, run} from './compiler.mjs';

const compiler = await WebAssembly.compile(
    await (await fetch('./ravelc.wasm')).arrayBuffer()
);
const library = await (await fetch('./stdlib.json')).json();
const sources = {
    'points.rl': 'let point = pattern { x=int "," y=int; }',
    'main.rl': 'import { point } from "./points.rl"\n' +
               'part 1 = #resource("point.txt").parse { point }.x'
};
const result = await compile(compiler, 'main.rl', sources, library);
if (result.error) {
    console.error(result.error);
} else {
    for (const input of ['01,2', '31,4']) {
        console.log(await run(result.module, {'point.txt': input}));
    }
}
```

The compiled bytes are a standalone module with zero imports. A JavaScript host can cache a `WebAssembly.Module` and call `run` with it repeatedly. The adapter creates a fresh instance per run. Large integers and part labels cross the boundary as decimal strings. Runtime errors return `{error}` and successful runs return `{parts}`. When a program calls `print`, each string appears in order in `result.printed` on success or `result.error.printed` on failure. A debugger pause carries the transcript so far in `result.printed`. Replace the previous transcript each time you resume. A worker lets an interactive host cancel a long-running build or program. The [specification](../SPEC.md#10-required-webassembly-target) defines the binary interface for other hosts.

## Run a compiled program

Suppose `main.rl` reads one integer per line from `depths.txt`. Build it with `./ravel build main.rl -o depths.wasm`. In Node.js, put this script beside the module and the release’s `compiler.mjs` adapter, then run it as an ES module.

```js
import {readFile} from 'node:fs/promises';
import {run} from './compiler.mjs';

const bytes = await readFile(new URL('./depths.wasm', import.meta.url));
const result = await run(bytes, {'depths.txt': '1\n3\n2\n4\n'});
console.log(result);
```

## Debug in a browser worker

The JavaScript adapter also exports `debug(compiler, entry, sources, library, resources, command)`. Use the same compiler module and project files as for `compile`. The source interpreter stops immediately before executing a project statement. File paths are project-relative. Lines and Unicode scalar columns start at 1.

```js
import {debug} from './compiler.mjs';

const step = command => debug(compiler, 'main.rl', sources, library, resources, command);
const first = await step({mode: 'step'});
if (first.paused) {
    const next = await step({
        after: first.paused.index, mode: 'continue',
        breakpoints: [{path: 'main.rl', line: 4}]
    });
    if (next.paused) console.log(next.paused.source, next.paused.locals);
}
```

A command returns `{paused}`, `{parts}`, or `{error}`. A pause includes its execution index, source span, reason, and up to 64 visible user bindings. Each binding reports its name, mutability, and a bounded display string. The closest lexical binding wins. `localsTruncated` indicates that additional bindings exist.

Each command replays the project’s immutable sources and input. Pass the last index as `after` to advance and reset it to zero after editing. **Step** enters the next executable project statement, including imported function bodies. **Continue** stops at the next executable statement that starts on a requested line, at completion, or after 100,000 additional project statement visits. The latter pause has reason `limit` and accepts another command. Declarations of functions and types, imports, and standard-library internals are skipped. Run the adapter in a worker so the host can cancel long computations by terminating the worker.

## Native host

The CLI treats the entry file's parent as the project root. Use `--root DIR` when an import needs a sibling directory higher in the project tree. The host resolves imports and resource directives relative to the declaring file. A custom `--stdlib DIR` names a directory containing `prelude.rl` and its imported modules. Source and resource filesystem lookups stay within their respective roots.

The Rust crate exposes `compile_bundle(entry, project, library)`, `eval::run(&program, &resources)` and `emit(&program)`. A native debugger can attach `eval::run_observed`. The observer receives the source span before each statement executes and can call `env.inspect()` to read locals, mutable cells and captured bindings at that stop.

## Compiler layout

| Component | Responsibility |
|---|---|
| `engine/src/syntax` and `ast.rs` | Tokenization, grammar and spanned syntax tree |
| `engine/src/lib.rs` and `check` | Bundle resolution, static types and effects |
| `engine/src/eval` and `grammar.rs` | Sequential execution, pattern selection and recognition |
| `std/` and `engine/src/builtins.rs` | Source library and trusted storage primitives |
| `runtime/` | Freestanding interpreter for the checked syntax tree and executable ABI |
| `src/wasm.rs` | Link the program and interpreter into one WebAssembly module |
| `src/browser.rs` and `web/compiler.mjs` | Browser compiler ABI and JavaScript adapter |

The executable contains the checked tree and source text for diagnostics. Its start function installs the program in VM-owned memory. Filesystem lookup belongs to the native CLI. The Wasm executable reads only the resource map passed in its run request.
