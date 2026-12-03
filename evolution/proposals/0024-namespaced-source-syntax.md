# RE-0024 · Library-defined pattern and match, and nested standard modules

| Status | First release |
|---|---|
| Accepted on main | Pending |

[RE-0025](0025-structural-concepts.md) revises the collection, ordering, and graph module layout.

[RE-0039](0039-standard-library-layers.md) moves the parser and runtime entry points into core.

## Decision

The prelude imports two ordinary syntax declarations. A host can omit either form or supply its own spelling. Programs using the shipped prelude still write:

```rl
let turn: Pattern<Int> = pattern {
    "R" n=int => n;
    "L" n=int => -n;
}
part 1 = match "L12" { turn(delta) => delta; }
```

The result is −12. Each recognition clause binds its own `n`. The match arm binds the resulting integer as `delta`.

| Source | Responsibility |
|---|---|
| [syntax/fragments.rl](../../std/syntax/fragments.rl) | Bind source-token readers. Derive `pattern_rules = clauses(text_pattern)` and `match_arms = clauses(match_arm)`. |
| [syntax/pattern.rl](../../std/syntax/pattern.rl) | Define `Pattern<T>`, `pattern`, `parse`, `scan` and the input combinators. A pattern contains a function from a bounded cursor and two offsets to a new offset and a capture. |
| [syntax/match.rl](../../std/syntax/match.rl) | Define `match [expr]`. A missing subject produces a unary matcher. An explicit subject is evaluated once. The selected arm runs with its caller’s bindings and control flow. |
| [collections/array.rl](../../std/collections/array.rl), [map.rl](../../std/collections/map.rl), [set.rl](../../std/collections/set.rl) | Declare the public aliases for native array and ordered-map storage and the ordered-map-backed set. Other collection modules own iteration, algorithms, ordering and counters. |
| [text.rl](https://github.com/yabalaban/ravel-lang/blob/01ffe116ab54c9bc50120aeda171476ff2a6780e/std/text.rl) | Define text as a private record of Unicode scalars. Native storage may pack scalars as UTF‑8. A resource slice retains its origin for diagnostics. Equality and hashing use its contents. |
| [runtime/intrinsics.rl](../../std/runtime/intrinsics.rl) | Bind the native operations and hold the opaque input cursor used during recognition. |

Rust parses and checks binders and projections. It executes the compiled clause bodies, maintains bounded input and source spans, and implements fail-fast control flow. A compiled recognition clause and a Ravel combinator use the same function signature. The evaluator represents both pattern values and text values as ordinary nominal records. The checker enforces read-only recognition when a driver is installed.

## Migration

Use `Pattern<T>` for explicit recognizer annotations. Change direct library imports to the module that owns the name. The previous flat storage, collection, parser and runtime paths are removed. A replacement prelude must explicitly export the syntax names it supplies. A module in the standard library imports the syntax it uses. The prefix `std/` and normalized relative imports work at every directory depth.

Host programs that inspect qualified nominal names should use their new defining paths. For example, the optional type now belongs to `std/option.rl`. The existing tagged encodings for text, lists, maps, sets, grids and ranges retain their shapes.
