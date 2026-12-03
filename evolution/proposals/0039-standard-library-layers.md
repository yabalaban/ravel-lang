# RE-0039 · Standard library layers and lexical extensions

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |
| Parameter syntax | Revised by [RE-0042](0042-simple-parameters.md) |

## Motivation

A project could import `sort` but could not define the same extension on `Iterable`. The compiler reserved shorter call forms and extensions on foreign receivers for library files. Repetition, tokenization and region splitting also lived alongside raw recognition calls. Moving those policies to another module required privileged access or duplicating the driver.

## Proposed behavior

A module can define an extension on a native type, an imported type, a concept or an inferred receiver. A client imports the extension by name. The following project module publishes both call forms.

```rl
export extension fn total(self: Iterable<Int>, initial: Int) {
    self.fold(initial, { (n, x) => n + x })
}
export extension fn total(self: Iterable<Int>) { self.total(0) }
```

After `import { total } from "./totals.rl"`, the expression `[2, 3].total(10)` produces 15 and `[2, 3].total()` produces 5. Importing a different name from the module does not bring `total` into scope. Overload checking uses the same full signature, ordered subsets and receiver mutability rules in every module. A method on a local nominal type still travels with the type. A transparent alias cannot acquire a separate nominal identity. Opaque fields remain private to their owner.

Core is the only layer with raw runtime access. The canonical intrinsic and fragment modules bind the native vocabulary. Core can import raw operations and publish checked wrappers. Re-exporting a raw operation fails at compile time. Fieldless opaque handles are restricted to core. All modules may declare opaque records.

The shipped prelude consists of selective re-exports. Higher modules use absolute core imports and relative imports of other higher modules. The [library guide](../../std/README.md) defines the dependency graph. Ordering owns the binary heap shared by stable ranking and Dijkstra. Each caller chooses its comparator, retention policy and tie order.

The core pattern API exposes `make_pattern` with a read-only callback, an opaque input and checked operations. A callback receives a half-open region and returns its next byte position and result. Only the current callback can operate on its input. Nested recognition restores the parent input on return, including after a mismatch. Invalid scalar offsets cause a bounds error. Inactive input operations cause a grammar error. Repetition, separators, line endings, sections, words and characters are ordinary higher-level policies.

## Alternatives and trade-offs

A directory-only migration would leave projects unable to compile the library algorithms. Global registration of extensions would allow an unrelated import to change method lookup. Lexical imports keep those choices local. A shared heap adds ordinary method calls but keeps sift logic and ordering comparisons in one implementation. The heap lives below Counter because Counter uses ranking.

## Compatibility and verification

Programs using the standard prelude retain their existing API. Update direct imports and custom library maps. There are no forwarding modules.

| Earlier location | Current location |
|---|---|
| `std/{option,result,range,failure}.rl` | Same filenames under `std/core/` |
| `std/runtime/intrinsics.rl`, `std/syntax/{fragments,match}.rl` | Same filenames under `std/core/` |
| `std/syntax/pattern.rl` | `std/core/pattern.rl` for drivers and forms, `std/patterns/{repetition,regions,tokens}.rl` for terms including `words_by` in tokens |
| `std/text/text.rl` and `slice` in text operations | `std/core/text.rl` and `std/core/slice.rl` |
| `std/collections/{array,map,access}.rl` | Same filenames under `std/core/`, with `reversed` in `std/collections/traversal.rl` |
| Collection and ordering concepts | `std/core/concepts.rl` |

Qualified variant names include their declaring path. Hosts must update checks for Option and Result. ABI v1 still uses dedicated output tags for the bundled Set and Grid. The same code moved to project modules has project-specific nominal identities. Native execution and Wasm share all these rules.

This revises [RE-0011](0011-type-owned-methods.md), [RE-0024](0024-namespaced-source-syntax.md), [RE-0025](0025-structural-concepts.md), [RE-0026](0026-standard-library-review.md) and [RE-0038](0038-writable-receivers.md).

## Decision and delivery

Implemented on the development branch. [Layer tests](../../engine/src/layers.rs) check the resolved import graph, core bootstrap, heap operations and execution of all higher modules as ordinary project files. [Conformance cases](../../scripts/conformance/projects.mjs) cover import scope, privacy, callbacks, nested inputs, Unicode offsets and runtime isolation. Release pending.

[RE-0040](0040-output-protocols.md) revises structured output and specifies how the type owner selects a representation.

[RE-0041](0041-default-module-visibility.md) makes declarations public by default and keeps selective re-exports explicit.
