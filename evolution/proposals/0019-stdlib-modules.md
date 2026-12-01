# RE-0019 · Standard library modules and collection contracts

| | |
|---|---|
| Status | Draft with a native implementation |
| First release | Pending |

A traversal needs an item type and a way to advance. A stored graph needs a way to enumerate vertices, including isolated ones. A shortest-path search can work from a neighbor function alone. Those differences determine where the operations belong.

```rl
let network = digraph(vertices: [8], edges: [(3, 1), (1, 4)])
part 1 = network.vertices()
part 2 = bfs(3, network.neighbors).path_to(4)!
```

The results are `[8, 3, 1, 4]` and `[3, 1, 4]`. The same builder implements graph literals and construction from two traversals.

## Module layout

| Module | Owns |
|---|---|
| `prelude.rl` | Public re-exports for ordinary project code |
| `intrinsic.rl` | Private bindings to native storage, recognition and failure operations |
| `collections.rl` | Structural constraints, iteration and shared algorithms. Also owns the existing foundational Option and collection constructors |
| `list.rl` | List-specific mutation and indexed reversal |
| `keyed.rl` | Map lookup and views, and set algebra |
| `ordering.rl` | Order syntax, stable sorting and bounded ranking |
| `counter.rl` | Frequency maps and ranking by count |
| `graph.rl` | Literal and runtime graph construction, vertex and adjacency queries |
| `search.rl` | BFS and Dijkstra over callbacks, with path and distance results |
| `grid.rl` | Rectangular grids, coordinates and directions |
| `patterns.rl` | Text patterns, combinators, parse and scan |

Rank and sort share the heap implementation. Plain sort passes its comparator directly so the checker can prove it read-only inside a pattern projection. Going through a callable field of an order record loses that proof. Graph vertex enumeration uses map keys. Path reconstruction uses list reversal. This puts each operation where another library module can reuse it.

The structural traversal design draws on Rust's single required iterator operation and derived methods such as find, enumerate and flat_map. Ravel's transforms retain its existing eager list semantics. Petgraph provides a reference for separating vertex enumeration, neighbor traversal and edge membership. [Rust Iterator](https://doc.rust-lang.org/std/iter/trait.Iterator.html) · [Petgraph Graph](https://docs.rs/petgraph/latest/petgraph/graph/struct.Graph.html)

## Public contracts

- `find(predicate)` returns the first matching item in an Option and stops pulling immediately. `enumerate()` pairs each item with its zero-based index. `flat_map(transform)` visits each returned iterable before advancing the outer traversal.
- `list.reversed()` returns a new list in reverse order. Map `keys()` and `values()` produce lists in insertion order. `lookup(key)` returns an Option and preserves the distinction between an absent key and a stored `None`.
- Set `union` starts with the left operand and appends previously unseen right-hand items in encounter order. `intersection` retains the order of the left operand. Both preserve their inputs.
- `graph(vertices: vs, edges: es)` and `digraph(vertices: vs, edges: es)` accept iterable vertices and endpoint pairs. They visit explicit vertices first and then edges. New endpoints are inserted on first encounter. Isolated vertices survive and duplicate edges collapse.
- `vertices()` includes isolated vertices. `has_vertex(v)` and `has_edge(a, b)` return false for missing vertices. `neighbors(v)` retains its checked lookup for a missing vertex.

## Embedding and compatibility

List mutators are still available through collections imports. Graph literal forms and neighbors remain available through grid imports. Existing nominal type identities and tagged values are preserved.

Hosts supplying custom library source must place raw primitive bindings in `std/intrinsic.rl`. For example, `export let storage_len = __len` binds the native operation. Another library module imports `storage_len` and calls it directly. Binding an intrinsic adds no runtime wrapper frame. Keeping the native identity at the call preserves callback effect checks and writable list and set places. Project modules use the public library operations. Core language operations such as arithmetic and subscripting still execute in the engine.

## Scope of this revision

The collection and graph operations above use the existing native representations. Map and set removal would need a decision about mutation, the returned value and reinsertion order. An edge iterator for both graph kinds would require a decision about enumerating undirected edges once, since the current stored representation records adjacency without a direction flag. These are candidates for separate changes.

For the next general-purpose modules, prioritize text construction and slicing with explicit Unicode scalar boundaries, followed by a recoverable result type once propagation semantics are agreed. Keep filesystem and clock access behind the embedding host so that the same program remains usable offline and in the browser. These are proposed follow-ups.

Native conformance cases Collections01–02, Graph04–05, List01 and Intrinsic01–03 and Order20 accompany the existing cases for bounded sort, structural traversal, pattern effects and nested writes.

[RE-0020](0020-stdlib-review.md) revises the ordering effect proof and adds keyed removal, text construction and slicing.
