# RE-0036 · Library query and traversal APIs

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

Provide explicit absence and failure with source-defined Option methods and a nominal Result type. Add grid width, height and optional lookup so callers can distinguish out-of-bounds positions from in-bounds absent values. Keep strict indexing and use the existing lazy fallback contract for explicit defaults.

Keep eager windows and add a cursor-based view. The signal-marker example takes only the windows required to find its first marker. Add scalar-aware text prefix, suffix, trim and split queries. Add best cost, goals and deterministic path queries to the existing Dijkstra result.

The graph import example names every required method and runs without the prelude. Conformance covers optional cells, zero-width grids, laziness and snapshots, Unicode text, recoverable result transformations, and tie order. Text parsers retain their established failure behavior. Dijkstra retains its positive-edge requirement.
