# RE-0023 · Standard-library types and the Rust boundary

| | |
|---|---|
| Status | Accepted on main |
| First tagged release | Pending |

The layout and the Text and recognizer representations in this decision were revised by [RE-0024](0024-namespaced-source-syntax.md). The source links below refer to this decision’s original commit.

## Decision

A Ravel author should be able to open a library type's declaration and see what gives it its identity. The compiler needs a small core of native data, language constructs for products, variants and functions, and two distinct interfaces for the parser and runtime.

| Owner | Definitions |
|---|---|
| Rust data types | `Unit`, `Bool`, arbitrary-precision `Int`, Unicode scalar `Char`, `Array<T>` and insertion-ordered `OrderedMap<K,V>` |
| [storage.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/storage.rl) | Source aliases `List<T>` and `Map<K,V>` |
| [collections.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/collections.rl) | The ordered-membership type `Set<T>`, the integer interval `Range`, and `Option<T>` |
| [grid.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/grid.rl) and [graph.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/graph.rl) | Nominal grid and graph types with row and adjacency storage |
| [types.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/types.rl) | Opaque nominal `Text` and `Grammar<T>`; Rust backs them with provenance-preserving UTF-8 and a captured recognizer, respectively |

A literal refers to its canonical type even if a project declares another type with the same spelling. A transparent alias such as `type List<T> = alias Array<T>` shares its target's identity. An ordinary record such as `Range` exposes its fields. The declaring module alone can construct or open an `opaque { ... }` record. This lets the grid constructor enforce equal row widths and prevents a caller from inserting a non-Unit value into set storage. Changing the public type vocabulary is a source-library decision; allocation, copy-on-write, checked scalar operations, diagnostics and the Wasm boundary remain implementation responsibilities.

## Three module boundaries

- [syntax.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/syntax.rl) binds the compiler's token readers and derives named fragments. `many` in a syntax declaration repeats **source tokens at compile time**. A project can export and re-export its own fragments.
- [parser.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/parser.rl) defines the combinators that consume **input text at run time**. `many { int }` here repeatedly applies an integer recognizer. A mismatch retains the input location. A fatal failure terminates the run.
- [runtime.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/runtime.rl) is the private module that can bind raw runtime operations. Other library modules import only the operations they use. Adding a Ravel module under `std/` includes it in the native and browser source bundles; the prelude selects public names.

For example, a project can use the source-defined `statements` fragment to capture a delayed lexical block:

```rl
syntax later { action=statements => action; }
var x = 1
let run = later { x += 2; x }
part 1 = x
part 2 = run()
```

The answers are 1 and 3. The compiler parses the statements once. Calling the closure performs the assignment. This fragment establishes a function boundary.

## Migration and scope

Custom library bundles should use the new module names and explicitly import the types and fragments they depend on. Replace `std/intrinsic.rl` with `std/runtime.rl`, `std/patterns.rl` with `std/parser.rl`, and the old capture categories `arm` and `pattern` with the exported `match_arm` and `text_pattern` fragments.

This review covers type ownership and the source-library foundation. Existing library operations are adapted to the new types. Bound mutators such as set insertion and removal still use Rust to update the original storage place. The host encoder recognizes the bundled Set, Grid and Range layouts to preserve their result tags. `match` remains a control construct; recognizer execution and value-pattern binding still use the compiler. Scope-exit registration, `defer`, and further method design are follow-up work. `#resource` remains the sole public `#` directive.

[RE-0040](0040-output-protocols.md) revises structured output and specifies how the type owner selects a representation.
