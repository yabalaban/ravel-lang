# Ravel standard library

Start at [the prelude](prelude.rl) to find a public name. It only re-exports declarations. Every library module imports its own dependencies. Declarations are public by default. Mark private helpers `local` and use `export import` to forward selected names. Projects get the prelude automatically and can choose extra operations with selective imports.

## Dependency rules

Each directory may import its own modules. The last column lists all other directories it may import. Imports must be acyclic.

| Directory | Responsibility | Other dependencies |
|---|---|---|
| `core/` | Language types, storage operations, concepts, parser fragments and bounded recognition | None |
| `patterns/` | [Repetition and separators](patterns/repetition.rl), [lines and sections](patterns/regions.rl), [characters and words](patterns/tokens.rl) | Core |
| `text/` | [Join, trim, split, prefix and suffix checks](text/operations.rl) | Core |
| `ordering/` | [Order expressions](ordering/order.rl), [binary heaps](ordering/heap.rl), [stable sorting and ranking](ordering/sort.rl) | Core |
| `collections/` | [Set](collections/set.rl), [Counter](collections/counter.rl), [transformations](collections/transform.rl), [selection](collections/selection.rl), [traversal](collections/traversal.rl) and [reductions](collections/reduce.rl) | Core, ordering |
| `grid/` | [Rectangular grids](grid/grid.rl) and [four-way movement](grid/direction.rl) | Core, text |
| `graph/` | [Graph literals and queries](graph/graph.rl), [BFS](graph/bfs.rl) and [Dijkstra](graph/dijkstra.rl) | Core, collections, ordering |

For example, Counter uses ranking, ranking uses a heap, and Dijkstra uses the same heap with a different comparator. Keeping the heap in ordering lets ranking work without importing collections. Equal keys retain input order in a sort. Equal costs retain discovery order in a search.

## What belongs in core

Only [intrinsics](core/intrinsics.rl) binds raw runtime operations. Its bindings cover scalar condition testing, storage traversal, length and mutation, bounded recognition, text slicing and failure reporting. Only core modules may import them. [Fragments](core/fragments.rl) binds raw parser handlers. Everything above core uses public Ravel declarations.

- [Array](core/array.rl) and [map](core/map.rl) name the storage types and expose their operations. [Access](core/access.rl) supplies the defaults imported by [structural concepts](core/concepts.rl).
- [Option](core/option.rl), [Result](core/result.rl), [Range](core/range.rl) and [fail](core/failure.rl) define the common vocabulary for absence, recoverable errors, traversal and fatal errors.
- [Text](core/text.rl) owns Unicode scalar storage. [Slice](core/slice.rl) preserves resource coordinates. The higher text layer builds operations on these primitives.
- [Function application](core/function.rl) defines the forward pipe, `choose` for selecting a value, and `repeat` for stepping a state until a predicate accepts it.
- [Output](core/output.rl) defines `Encode`, `Display` and `Debug`. The modules that own Set, Grid and Range choose their representations with ordinary Ravel methods. The host receives lists, nested lists and records respectively.
- [Match](core/match.rl) dispatches on values. [Pattern](core/pattern.rl) owns the recognizer representation, `parse`, `scan` and checked operations for composing recognizers. The patterns layer decides how to interpret separators, whitespace and line endings.

## Import a module

```rl
import { digraph, neighbors } from "std/graph/graph.rl"
import { bfs, distance_to } from "std/graph/bfs.rl"
import { unwrap } from "std/core/option.rl"

let routes = digraph { "oak" -> "elm"; "elm" -> "ash"; }
part 1 = bfs("oak", routes.neighbors).distance_to("ash")!
```

The answer is `2`. This example also works with an empty prelude. Use absolute `std/core/` paths for core and relative paths for other dependencies within the library. This allows an application to copy the higher layers unchanged into its own project.

## Write an extension

A method declared on a nominal type in its defining module travels with that type. An extension on an imported type, native storage, an alias or a concept is visible where declared or imported by name. Neither form opens another module's opaque fields. Put the full signature first when supplying shorter call forms.

```rl
extension fn total(self: Iterable<Int>, initial: Int) {
    self.fold(initial, { (n, x) => n + x })
}
extension fn total(self: Iterable<Int>) { self.total(0) }
part 1 = ([2, 3].total(), [2, 3].total(10))
```

This project returns `(5, 15)`. A client can import `total` to get both forms. For writable operations use `var self` and call the method on a writable place. See [Set](collections/set.rl) for an example.

## Define a text term

```rl
import { words_by } from "std/patterns/tokens.rl"
syntax cells { rule=text_pattern => words_by(",🦀", rule); }
part 1 = "1,🦀2,,3".parse { cells { int } }
```

The result is `[1, 2, 3]`. The tokenizer skips empty fields. Use `sep(",") { int }` when a comma commits to another integer. For a custom recognizer, import `make_pattern` from [core/pattern.rl](core/pattern.rl). Its read-only callback receives a bounded input and two UTF-8 byte offsets. Return the next offset and captured value. Every offset must lie on a scalar boundary inside the supplied region.

## Check a change

Run `cargo test -p ravel-engine --lib layers::`. The tests inspect resolved imports, bootstrap core, and compile and run every higher module and the prelude as unchanged project files with an empty implicit prelude. Keep a new algorithm in the highest layer that owns its behavior. Import the smallest concept it needs. For example, a single-pass fold only needs `Iterable`.
