# RE-0020 · Adversarial review of the standard library

| | |
|---|---|
| Status | Draft with a native implementation |
| First release | Pending |

The starting point was [RE-0019](0019-stdlib-modules.md). The native suite had 197 passing projects. The review used three questions. Can a well-typed composition fail unexpectedly? Can a caller recover from ordinary absence and locate invalid input? Can a library author express the operation once and preserve its effects, complexity and ordering?

## Highest-impact findings

| Caller program or failure | Change | Regression evidence |
|---|---|---|
| A read-only pattern could call `sort` but could not call `rank(order { descending ... })` or counter ranking with pure keys. | Track known callable fields through immutable records and through simple record constructors that forward their parameters or module functions. Sort and rank now use the same order record. Mutable, opaque or effectful callbacks still require proof. | Review01–03, Review20, Order05, Order20 |
| A record with unrelated `parents`, `distances` and `start` fields acquired `path_to`. Editing the parent of a genuine result could create a cycle. | Bind search result methods to their result types. During reconstruction each parent must be one distance step closer. An inconsistent chain produces a diagnostic. | Review07–08 |
| A weighted search with no reachable goal terminated the whole program. | `try_dijkstra(start, moves, goal: predicate)` returns `None` on exhaustion and `Some(routes)` on success. Invalid weights and callback failures propagate. `dijkstra` retains its existing strict contract. Parallel equal-cost edges contribute one entry per predecessor. | Review09–10 and seeded Bellman–Ford comparisons in G02 |
| A bad window size and an explicit user callback failure both reported the implementation of `fail` in the stdlib. | Attribute library requirement, bounds and key failures to the invoking project expression. A failure that already has a project location retains it. Resource parse diagnostics keep their input spans. | Review05–06, Review16–17 |
| A consumer could not request an eager prefix from an unsized traversal without writing its own loop. | `take(n)` returns a list, opens no cursor for zero, and stops after the nth successful pull or earlier exhaustion. A negative count fails before traversal. | Review04–05 |

## Findings from follow-up passes

- **Keyed mutation.** A map or set could grow but could not delete a key. `remove(key)` requires a writable receiver and returns whether the key existed. Removal preserves the order of survivors. Reinsertion appends the key. Bound mutators, nested places and snapshots use the same semantics as other mutations. Ordered deletion can shift the suffix. A miss leaves shared storage intact. Review11–13 cover these cases.
- **Text.** A character traversal could not produce text. `text(chars)` constructs text from an iterable of Unicode scalars, and `parts.join(separator)` combines text pieces in encounter order. Both are eager and collect their input before packing. `s.slice(lo..hi)` uses zero-based scalar boundaries and requires `0 <= lo <= hi <= s.len()`. Contiguous slices preserve the original resource location. Newly constructed text has no single source span. Indexing one scalar now visits only the required prefix on success. Review14–17 and Review21 cover astral scalars, combining marks, empty boundaries, bounds errors and nested slices.
- **Collection symmetry.** `max()` and `min()` share one traversal, keep the first equivalent item and fail on empty input. `least_common()` now supports the same unlimited call as `most_common()`. Review01 and Review18–19 cover the additions.
- **Type syntax.** `var m:Map<Int,Int>=map()` previously treated the end of the type as the start of a comparison. The type parser now consumes its closing angle and leaves the assignment token. Expression-level `>=` retains its meaning. Review11 uses both forms. Review22 nests a compact initializer inside a delimited syntax clause.

## Final pass and remaining design choices

The release CLI passed 219 native conformance projects, including 40 fixed-seed Unicode round trips and slices checked against a separate scalar-array implementation. The workspace also ran the Rust suite. The final pass included callback effects, zero demand, snapshots, missing keys, duplicate edges, empty inputs and original file coordinates.

Ravel now covers eager transformations and reductions, ordered maps and sets, stable ranking, graph construction and search, pattern matching and text construction. Lazy transformation pipelines would change when callbacks run and how cursors are retained. An edge-enumeration API needs a convention for undirected edges and self-loops. Grapheme indexing and normalization would introduce a separate text-unit contract. These remain optional designs. The read-only checker remains conservative for callbacks returned by arbitrary record factories. This review covers native execution.

Subsequent decisions introduce [opt-in lazy selection](0021-pattern-selection.md) and [ordered graph arcs](0022-graph-arcs.md). Retain Unicode scalar units for indexing, lengths and slices. A future user-facing grapheme operation should name its units explicitly. Existing text operations preserve input scalars exactly.
