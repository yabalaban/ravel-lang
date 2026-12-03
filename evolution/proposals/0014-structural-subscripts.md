# RE-0014 · Structural subscripts and membership

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

## Decision

A project type can supply a read, optional lookup, membership test or replacement independently. The checker resolves each operation from the receiver and checks its effects. For example, a histogram supplies its own absent-key policy in ordinary Ravel.

```rl
export extension fn at(self: Counter<_>, _ key) {
    self.counts[key, default: 0]
}
```

| Expression | Operation on a project receiver |
|---|---|
| `value[key]` | `at(key) -> Item` |
| `value[key, default: fallback]` | `lookup(key) -> Option<Item>`. On a miss evaluate the fallback in the caller. |
| `key in value` | `contains(key) -> Bool` |
| `place[key] = item` | `updated(key, item) -> Self`. Write the replacement to the enclosing place. |

The source constraint `Indexable<Key, Item>` describes the first operation. Each write still requires a mutable root binding. Assignment evaluates each key once, saves any needed read, evaluates the right operand, then stores from the leaf outward. Calling a retained mutator such as `xs[k].push` updates the current slot each time. A setter may change a sibling slot through another reference to the root binding.

## Storage boundary

The table records the original design. [RE-0038](0038-writable-receivers.md) revises the storage and recognition bindings. The current set is listed in [intrinsics.rl](../../std/runtime/intrinsics.rl).

| Private standard-library operations | Reason for native support |
|---|---|
| `__cursor`, `__len`, `__dense_len` | Snapshot traversal, storage size and the length of densely indexed list or text storage. Ravel constructs the index range |
| `__empty_map`, `__empty_set` | Allocate insertion-ordered keyed storage |
| `__push`, `__pop_last`, `__add` | Update the resolved list or set storage place with copy-on-write semantics |
| `__grid`, `__grid_shape` | Check rectangularity at construction and expose the dimensions of checked grid storage |
| `__graph_storage`, `__adjacency` | Wrap and project the checked adjacency map without copying its sets |
| `__recognize` | Attempt recognition on a bounded Unicode cursor, preserve mismatch data spans and enforce scan progress |
| `__pattern`, `__match_region`, `__match_step`, `__reject_region` | Run a checked pattern driver over bounded input and carry recoverable mismatches through source callbacks |
| `__line_bounds`, `__word_bounds`, `__after_literal` | Locate line endings, token spans and literal prefixes in shared UTF-8 text storage |
| `__fail` | Report a runtime requirement diagnostic with a source span |

Built-in storage still supplies strict indexing, keyed lookup and membership. Grid coordinate predicates and exactly-one-cell search use Ravel loops, range membership and indexing. Missing and repeated cells report a requirement error with a distinct message for each case.

## Compatibility and verification

Counter reads, missing-key behavior, read-only enforcement and host value encodings retain their contracts. Native conformance cases Index01–08 cover imported methods, lazy defaults, effect restrictions, nested writeback and retained mutators. Grid01–04 cover rectangularity, negative and large coordinates, empty rows and missing or repeated matches.
