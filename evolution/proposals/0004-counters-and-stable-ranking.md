# RE-0004 · Counters and stable ranking

| | |
|---|---|
| Status | Accepted |
| Implementation | [Ravel prelude](../../std/prelude.rl) and compiler |
| First tagged release | Pending |

## Motivation

A signal log can ask for the most frequent IDs or the smallest readings. Both operations need a predictable answer when equal keys straddle the cutoff. The first occurrence in the input wins that tie.

```rl
let counts = counter([8, 3, 8, 3, 5, 5])
let leaders = counts.most_common(2).map { (item, _) => item }
```

All three IDs occur twice. The result is `[8, 3]`, the first two distinct IDs encountered.

## Decision

Construct a nominal `Counter<K>` from an iterable of hashable keys. Reading an unseen key returns zero and preserves the counter. Use `items()` for first-seen order and `most_common(n)` for the highest frequencies. The nominal type gives the compiler a specific receiver for zero-on-miss reads and read-only subscripts.

`sort` returns a new list. A key function orders values by an integer, character or text; its default is the identity. A nonnegative `first` selects a prefix of the full stable result. For positive limits, visit every item and compute its key once. For zero, skip all key calls. Implementations can retain only the best candidates when a limit is small.

An explicit `first:` makes the skipped key visible in `xs.sort(first: 3)`. A positional argument supplies the key in this proposal. The subsequent [argument-label decision](0010-argument-labels.md) changes this spelling to `key:`. Library extension declarations may provide reduced call forms; taking a bound method as a value preserves its full signature. See the [language contract](../../SPEC.md#counters-and-stable-ordering-on-main) for limits, types and dispatch.

## Alternatives and verification

A mutable map with a default already supports incremental or weighted updates. A counter covers the common case of one increment per input occurrence. A full sort followed by taking a prefix specifies the ordering, but may use more memory than selecting a few results requires.

[Signal ranking](../../examples/signal-ranking/) includes a tie that crosses the ranking cutoff and repeated values at the numeric cutoff. Its expected answers are 11 and 6. Use the compiler and standard library from the same checkout for this addition.
