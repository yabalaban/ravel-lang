# Embedding Ravel

Ravel separates compilation from a run. Compilation takes an entry path and two source maps. The host supplies a fresh resource map for each execution. All three maps use case-sensitive UTF-8 paths with slash separators. Put user modules in the project map and the trusted, versioned standard library under `std/` in the library map.

## JavaScript

Build the browser compiler with `cargo build --locked --lib --release --target wasm32-unknown-unknown`. Use the resulting `ravel_lang.wasm` with [compiler.mjs](../web/compiler.mjs). The documentation build serves these files as `ravelc.wasm` and `compiler.mjs`. After fetching the assets, the following operations work offline.

```js
import {compile, run} from './compiler.mjs';

const compiler = await WebAssembly.compile(
    await (await fetch('./ravelc.wasm')).arrayBuffer()
);
const library = {
    'std/prelude.rl': await (await fetch('./prelude.rl')).text()
};
const sources = {
    'points.rl': 'export let point = grammar { x=int "," y=int; }',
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

The compiled bytes are a standalone module with zero imports. A JavaScript host can cache a `WebAssembly.Module` and call `run` with it repeatedly. The adapter creates a fresh instance per run. Large integers and part labels cross the boundary as decimal strings. Runtime errors return `{error}` and successful runs return `{parts}`. A worker lets an interactive host cancel a long-running build or program. The [specification](../SPEC.md#10-required-webassembly-target) defines the binary interface for other hosts.

## Run a compiled program

Suppose `main.rl` reads one integer per line from `depths.txt`. Build it with `./ravel build main.rl -o depths.wasm`. In Node.js, put this script beside the module and the release’s `compiler.mjs` adapter, then run it as an ES module.

```js
import {readFile} from 'node:fs/promises';
import {run} from './compiler.mjs';

const bytes = await readFile(new URL('./depths.wasm', import.meta.url));
const result = await run(bytes, {'depths.txt': '1\n3\n2\n4\n'});
console.log(result);
```

## Native host

The CLI treats the entry file's parent as the project root. Use `--root DIR` when an import needs a sibling directory higher in the project tree. The host resolves imports and resource directives relative to the declaring file. A custom `--stdlib DIR` names a directory containing `prelude.rl`. Source and resource filesystem lookups stay within their respective roots.

The Rust crate exposes `compile_bundle(entry, project, library)`, `eval::run(&program, &resources)` and `emit(&program)`. A native debugger can attach `eval::run_observed`. The observer receives the source span before each statement executes and can call `env.inspect()` to read locals, mutable cells and captured bindings at that stop.

## Compiler layout

| Component | Responsibility |
|---|---|
| `engine/src/syntax` and `ast.rs` | Tokenization, grammar and spanned syntax tree |
| `engine/src/lib.rs` and `check` | Bundle resolution, static types and effects |
| `engine/src/eval` and `grammar.rs` | Sequential execution, pattern selection and recognition |
| `std/prelude.rl` and `engine/src/builtins.rs` | Source library and trusted storage primitives |
| `runtime/` | Freestanding interpreter for the checked syntax tree and executable ABI |
| `src/wasm.rs` | Link the program and interpreter into one WebAssembly module |
| `src/browser.rs` and `web/compiler.mjs` | Browser compiler ABI and JavaScript adapter |

The executable contains the checked tree and source text for diagnostics. Its start function installs the program in VM-owned memory. Filesystem lookup belongs to the native CLI. The Wasm executable reads only the resource map passed in its run request.
