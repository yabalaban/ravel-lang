# RE-0029 · Pair combinations over iterables

| Status | First release |
|---|---|
| Draft with implementation | Pending |

```rl
let points = [(0, 0), (1, 0), (2, 1), (3, 0)]
let row = match { (_, y) => y; }
part 1 = count _ in points.pairs() where true
part 2 = count _ in points.pairs(by: row) where true
```

The counts are 6 and 3. Grouping at generation time lets a caller skip every cross-group comparison. The source can be any iterable. For each item, the cursor yields a pair with each earlier position in the same group, earliest first. Equal values at different positions still form a pair. A traversal of fewer than two items yields nothing.

Each cursor opens its own source traversal, pulls on demand, and retains the items seen so far. It evaluates the optional key once per consumed item. Taking a prefix can stop partway through a group. Storage grows linearly with consumed items even when a group yields quadratically many pairs.

[Traversal implementation](../../std/collections/traversal.rl) · [Conformance cases Pairs01–02](../../scripts/conformance/projects.mjs)
