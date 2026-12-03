# RE-0016 · Callback and host representation contracts

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

A named function can declare which callback parameters must be read-only. The qualifier follows the parameter colon and precedes a function type.

```rl
fn evaluate(_ f: readonly fn(Int) -> Int, _ value: Int) { f(value) }
```

The checker verifies callback effects at the call site and tracks requirements through immutable aliases and higher-order calls. The same proof permits fresh local mutation inside the callback and rejects captured writes and resource reads. The Dijkstra declaration applies the qualifier to its moves and goal functions.

Part values can contain nominal data declared in the entry module or exported from its defining module. Private nominal types from imported modules serve as handles. A consumer can publish their printable projections. This applies to nested part values and replaces the compiler's list of search-result types. A project returning a formerly printable private module type can export that type to preserve the encoding.

Contract01–09 cover a project-defined restriction, forwarded effects, private module results, phantom and nested parameters, and callback contracts on values stored in records or lists. Existing graph, grid and weighted-search projects cover the public projections and tagged values.

[RE-0040](0040-output-protocols.md) revises structured output and specifies how the type owner selects a representation.
