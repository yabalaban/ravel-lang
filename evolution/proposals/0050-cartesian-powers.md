# RE-0050 · Lazy Cartesian powers

| Status | First release |
|---|---|
| Draft with implementation | Pending |

```rl
let presses = ["a", "b"].cartesian(repeat: 3)
part 1 = presses.take(2)  // [["a","a","a"], ["a","a","b"]]
```

The prelude exports `cartesian` from collection traversal. It accepts any iterable and a nonnegative integer length. Each row is a list because the length can be determined at runtime. For a finite source of size m, length n yields mⁿ rows. Positions are independent, duplicate source values retain their multiplicity, and the rightmost position varies fastest. Length zero yields one empty list even for an empty source. A negative length raises a requirement error when constructing the view.

Each cursor pulls source items on demand and caches them for reuse. It stores the requested row's indices and the source prefix it has seen. Cursors can be advanced independently. On an infinite input and a positive length, the last position can advance forever.

[Pair combinations](0029-pair-combinations.md) visit each pair of distinct source positions once. Cartesian powers model independent choices at every position. Both operations use ordinary library cursors.
