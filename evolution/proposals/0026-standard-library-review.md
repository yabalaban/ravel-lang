# RE-0026 · Standard library layout and traversal review

| Status | First release |
|---|---|
| Accepted | Pending a tag |

[RE-0039](0039-standard-library-layers.md) updates the module layout and direct import paths.

## Module ownership

Put a domain's primary type alongside its related algorithms. A domain with one self-contained module can keep a single file. The prelude still exports the same 103 distinct names. See the [source guide](../../std/README.md) for the full library.

| Previous direct import | Current owner |
|---|---|
| `std/graph.rl` | `std/graph/graph.rl` for graph types, constructors, literals, and adjacency queries |
| `std/grid.rl` | `std/grid/grid.rl` for `Grid` and its operations, and `std/grid/direction.rl` for `Direction`, turns, and steps |
| `std/text.rl` | `std/text/text.rl` for `Text` and `from_scalars` |

Ordinary prelude programs require no source changes. Update direct imports and host code that inspects qualified type names, including the `Direction` variant tag. A replacement standard library providing text literals must define the canonical opaque type at `std/text/text.rl`. The ABI still encodes text and grids using the `Text` and `Grid` tags.

## Implementation decisions

- **Graph search.** BFS collects one layer at a time. It retains only the current and next layer as traversal work, in addition to the distances and parents required by its result. Neighbor order determines the first parent. Dijkstra checks the cheapest pending cost against the best goal before removing the heap root. Every vertex tied at that cost remains eligible. The heap length is constant during a sift.
- **Collection traversal.** Extrema match the first pull of an `Iterable` to seed the result. They keep the first item on ties and report the empty-input failure at the caller. Windows yield a copy-on-write snapshot when the ring is in order and copy the two contiguous ranges when it wraps. Returned windows remain independent after a write.
- **Patterns and collections.** Repetition matches `(next, Some(value))` directly from the bounded recognizer. A required item following a separator still propagates its mismatch with source coordinates. Both counter rankings use one tuple matcher for the frequency key. The map factory uses the Ravel empty-map literal, which already checks key requirements and instantiates fresh types at each call. This removes a native primitive.
- **Grid scans.** Coordinate containment compares the two coordinates with their bounds. A scan for a unique value fetches each row once and indexes it directly. A second hit still fails immediately.
- **Other modules.** Stable ranking retains its bounded heap and caches keys in encounter order. Set intersection retains its left-hand traversal to preserve ordering. Text slicing keeps the runtime hook that preserves input origins. Writable storage and bounded cursor failures stay at the runtime boundary. Pattern drivers remain private to their declaring module.

## Verification

The cross-target conformance suite checks imports with an empty prelude, the host encodings, window independence across ring wraps, user-cursor pull counts, and static rejection of invalid map keys. Existing fixtures cover BFS order, weighted ties, error source spans, read-only callbacks, Unicode input, and stable ranking.

The review also compared optimized native CLI builds on identical inputs. Layer-wise BFS reduces retained queue entries on deep traversals. It can add per-layer overhead on a path with only one vertex in each layer. Measure the graph shapes and collection widths that matter for a particular workload.
