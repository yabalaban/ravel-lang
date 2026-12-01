# RE-0007 · Structural constraints for the source standard library

[RE-0025](0025-structural-concepts.md) renames the declaration to `concept`. Examples below use the original spelling.

| | |
|---|---|
| Status | Draft |
| Decision | Open |
| First release | Pending |

## Motivation

A module can already declare `type Batch<T> = { values: List<T> }`. Its author can use `batch.values.fold(0, add)`. To make `batch.fold(0, add)` work today requires changes beyond that module. The checker and evaluator currently recognize a fixed set of iterable types. [RE-0011](0011-type-owned-methods.md) establishes the type-owned operations needed for project-defined traversal.

## Proposed behavior

Keep existing nominal record and variant declarations. Allow a module to define receiver operations for its own types. Infer structural requirements for algorithms and permit explicit bounds for public APIs. The following spelling is exploratory.

```rl
constraint Iterable<S, A> = requires (s: S) {
    s.iter() -> fn() -> Option<A>
}

type Batch<T> = { values: List<T> }
extension fn iter(self: Batch<_>) { self.values.iter() }
```

An iterator value yields the next item on each call and returns `None` once exhausted. A `for` loop evaluates its receiver once and traverses a snapshot. An implementation may specialize the built-in traversals. A record wrapping a list can delegate to the list's iterator. A tree can expose several named traversal values if traversal order matters to its callers.

At a call on `Batch<Int>`, resolve the type-owned `iter` operation and unify its result with the required function type. This determines `A = Int`. Pass the selected operations to the generic implementation or specialize it for those operations. In either case the checker selects them before execution. Reject ambiguous or circular evidence. Check the generic body with only its declared requirements and ordinary operations on its local data. Access to trusted Rust primitives remains restricted to the standard library.

[RE-0013](0013-structural-parameters.md) records the accepted parameter and traversal syntax. Its native implementation covers the list wrapper and unsized tree examples. [RE-0014](0014-structural-subscripts.md) records structural indexing, membership and replacement. The inventory below retains the original migration targets.

## Standard-library audit

These are candidate requirements on callers. An algorithm may use a concrete list, map or heap internally without requiring its caller to supply one.

| Public operations | Required from the caller or receiver | Implementation boundary |
|---|---|---|
| `Option`, `None`, `Some` | A payload type | Already a Ravel variant. The postfix unwrap operator has dedicated checker and evaluator rules today. It could lower to a source function using `match`. |
| `len`, `indices` | A size operation for `len`. A dense zero-based index domain for the current list/text `indices`. | Storage supplies length for lists. A range can compute its length. A dense sequence can build `0..len` in source. |
| `contains`, `in` | Membership for a particular key type | A list can scan using equality. Sets and maps use keyed lookup. Map membership checks keys even though iteration yields pairs. Range membership can use bounds. |
| `push`, `pop_last`, `add`, indexed writes | Writable receiver plus the corresponding operation | List buffer growth and set storage can stay primitive. User-defined mutators need a general writable-receiver rule, including single evaluation of nested receiver expressions. |
| `map()`, `set(xs)`, `to_set` | Empty map construction, or iterable input with hashable elements for sets | Keep storage creation and insertion primitive. Set construction now uses a Ravel loop over an empty set and calls `add`. Both `set(xs)` and `xs.to_set()` use that implementation. |
| `map(f)`, `filter`, `fold`, `adjacent_pairs`, `windows`, `zip` | Iteration, appropriate callbacks, two traversals for zip | Eager output lists are an implementation choice of these APIs. Implement windows with a buffer and zip with two cursors to remove their current input-length requirements. Specify consumption and evaluation order for effectful cursors. |
| `sum`, `min`, `count_distinct_by` | Integer items for today's sum, ordered items for min, hashable projected keys for distinct count | Source reductions. Empty sum gives zero. Empty min fails. |
| All `sort` forms | Iteration and order on the item or projected key | Stable ordering and bounded heap selection stay in Ravel. Full sort can collect once to avoid requiring input length. Preserve one key evaluation per item for positive limits and no key calls for zero. |
| `Counter`, `counter`, counter indexing, `items`, `most_common`, `least_common` | Iterable hashable keys for construction. Read-only lookup for indexing. | Store counts in an insertion-ordered map. Define zero-on-miss in Ravel. Rank by integer frequency, preserving first-seen ties. The counted keys need no ordering. |
| `grid`, grid indexing, `contains_pos`, `only_position` | Rows and dimensions, coordinate lookup, equality for searching by value | A source grid can own validated storage and its dimensions. Rectangularity and exactly-one-match depend on values. Preserve bounds, mutation and the public Grid encoding if storage moves. |
| `Direction`, `left`, `right`, `step` | The concrete four-case variant | Already ordinary exhaustive case analysis in Ravel. |
| `neighbors`, `Edge`, `edge`, `bfs`, `dijkstra` | Hashable states and a callback yielding neighbors or weighted moves. Dijkstra also needs a goal predicate. | The stored graph can expose adjacency through a lookup. Both algorithms already live in Ravel. Preserve discovery order, positive edge costs, and Dijkstra's callback-effect restrictions. |
| `distance_to`, `path_to`, `states_on_any_best_path` | Search result records and hashable state keys | Source algorithms over distances and parent maps. A module-level representation or visibility rule could replace the checker's hard-coded exclusion of search result types from printable data. |
| `fail` | A text message | The runtime raises a diagnostic at the active source span. Libraries choose when an operation fails. |

## Alternatives and trade-offs

An explicit conformance declaration can disambiguate multiple implementations. A first structural design can obtain the same predictability by resolving the required operations on the type in its defining module. Additional interpretations can be explicit values, such as a sorting key or a named tree traversal. The syntax of constraints, built-in operation lookup, and user-defined mutation are separate decisions.

Keep scalar operations, memory representation, copy-on-write updates, checked storage, execution and host diagnostics in Rust. Expose only the operations that source algorithms need. A signature can establish a comparison or hash operation. Transitivity, equal keys hashing alike, stable encounter order and snapshot behavior also need laws and conformance tests.

## Verification

First exercise a project-defined `Batch<Int>` that works with `for`, `map` and `fold` through its single iterator method. Require a useful compile-time error if an iteration-only algorithm indexes the receiver or takes its length. Then implement the counter's lookup in Ravel and remove the checker's and evaluator's checks for its module-qualified name. Run both examples through the native evaluator and emitted Wasm, including mismatched key types, read-only subscripts, and snapshot iteration during mutation.
