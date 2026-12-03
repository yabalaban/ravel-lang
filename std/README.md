# Ravel standard library

Start with [the prelude](prelude.rl) to find the public name you want. Each re-export points to the Ravel module that defines it. Programs using the shipped prelude can call these names directly.

## Browse modules

| Area | Where to read |
|---|---|
| Collection types and access | [Array and list](collections/array.rl), [map](collections/map.rl), [set](collections/set.rl), and [counter](collections/counter.rl) own their representations and methods. [Access](collections/access.rl) supplies the default storage operations used by the [collection concepts](collections/concepts.rl). |
| Collection algorithms | [Transform](collections/transform.rl) maps or filters items. [Selection](collections/selection.rl) finds items and defines lazy pattern selection. [Traversal](collections/traversal.rl) zips, enumerates, and builds eager windows or lazy window views. [Reduction](collections/reduce.rl) folds or summarizes a traversal. |
| Ordering | [Comparable](ordering/concepts.rl) names the requirements. [Order](ordering/order.rl) defines the syntax for choosing a key and comparator. [Sort and rank](ordering/sort.rl) implement stable ordering and bounded top-N selection. |
| Graphs | [Graph](graph/graph.rl) owns adjacency, graph literals, and queries. [BFS](graph/bfs.rl) takes a neighbor function. [Dijkstra](graph/dijkstra.rl) takes a function returning weighted moves. Both can search an implicit graph. |
| Grids | [Grid](grid/grid.rl) owns rectangular storage, dimensions, strict indexing and optional lookup. [Direction](grid/direction.rl) supplies turns and steps for four-way movement. |
| Text | [Text](text/text.rl) owns Unicode scalar storage. [Text operations](text/operations.rl) construct, join, slice, split, trim and check prefixes and suffixes. |
| Syntax and parsing | [Fragments](syntax/fragments.rl) defines the token captures. [Match](syntax/match.rl) dispatches on a value. [Pattern](syntax/pattern.rl) owns the recognizer and composes repetition, separators, lines, sections, and words. |
| Shared modules | [Option](option.rl) represents absence, [Result](result.rl) represents a recoverable failure, [Range](range.rl) defines half-open integer traversal, and [fail](failure.rl) raises a requirement error. |
| Runtime boundary | [Intrinsics](runtime/intrinsics.rl) binds the host operations used for storage, writable places, text slices, bounded recognition, and diagnostics. |

## Import a module

```rl
import { digraph, neighbors } from "std/graph/graph.rl"
import { bfs, distance_to } from "std/graph/bfs.rl"
import { unwrap } from "std/option.rl"

let routes = digraph { "oak" -> "elm"; "elm" -> "ash"; }
part 1 = bfs("oak", routes.neighbors).distance_to("ash")!
```

The answer is `2`. Paths beginning with `std/` resolve from the library root, including imports written in a nested project file. Paths beginning with `./` or `../` resolve from the importing module.

## Write a library algorithm

When adding an algorithm, import the smallest concept that supplies its operations. For example, `fold` accepts `Iterable<_>` and uses a single traversal. It also works with a user-defined cursor that has no length or subscript. Keep code that reads an opaque representation in the module that owns the type.
