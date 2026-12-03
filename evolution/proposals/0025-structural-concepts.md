# RE-0025 · Structural concepts and standard-library domains

| Status | First release |
|---|---|
| Accepted | Pending a tag |

[RE-0039](0039-standard-library-layers.md) consolidates the structural concepts in `std/core/concepts.rl`.

## Decision

Declare a named set of static requirements with `concept`. A type satisfies a concept whenever it supplies the required operations or meets its type-formation requirements. Each concrete call is checked, including requirements unused in the function body.

```rl
import { Countable } from "std/collections/concepts.rl"
concept Measured { Countable }
fn size(_ value: Measured) { value.len() }
part 1 = size([5, 8])
```

The result is `2`. A user-defined type can supply its own `len() -> Int` and use the same function. The checker verifies the signature. A semantic law such as a nonnegative length remains the responsibility of the implementation.

`concept` also covers requirements beyond method signatures. For example, `Hashable` requires that `OrderedMap<Self, Unit>` can be formed. Composition, inference, visibility, and method selection follow the existing structural rules.

[RE-0026](0026-standard-library-review.md) groups the graph, grid, and text declarations with their domain modules.

## Standard library

| Previous module under `std/` | Direct imports now live in |
|---|---|
| `collections/iterable.rl` | `collections/concepts.rl` defines `Iterable`, `Countable`, `Indexable`, and `Hashable`. `ordering/concepts.rl` defines `Comparable`. `collections/access.rl` supplies storage access and iteration. |
| `collections/algorithms.rl` | `collections/transform.rl` for map and filter operations, `selection.rl` for matching, finding, and taking items, `traversal.rl` for enumeration, pairs, windows, and zip, and `reduce.rl` for folds and summaries. All four live under `collections/`. |
| `collections/ordering.rl` | `ordering/order.rl` defines order descriptors. `ordering/sort.rl` implements sort and rank. |
| `search.rl` | `graph/bfs.rl` owns breadth-first traversal and path reconstruction. `graph/dijkstra.rl` owns weighted edges, shortest routes, and traversal of optimal predecessors. |

The collection concepts import the storage defaults directly. With an empty prelude, a module importing only `Countable` can still use its promised `len()` on an array. Ordering and collection concepts can be imported separately and composed by the caller.

## Migration and verification

Replace the declaration keyword `constraint` with `concept`. The former is available as an identifier. Rename any existing identifier called `concept`. Programs relying on prelude exports can continue to use the same library names. Update selective imports using the table above. Hosts inspecting qualified nominal names should replace the `std/search.rl` prefix with `std/graph/bfs.rl` for `BfsTree`, or `std/graph/dijkstra.rl` for `Edge` and `Routes`.

The conformance suite checks the keyword change, structural satisfaction, and selective imports under an empty prelude on native and WebAssembly. Editor tests check suggestions and highlighting for the keyword.

[RE-0040](0040-output-protocols.md) revises structured output and specifies how the type owner selects a representation.
