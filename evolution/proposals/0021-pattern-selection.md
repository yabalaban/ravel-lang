# RE-0021 · Pattern-directed control flow and lazy selection

| | |
|---|---|
| Status | Draft with a native implementation |
| First release | Pending |

```rl
let readings = [None, Some(-2), Some(4), Some(7), Some(11)]
part 1 = readings.select { Some(n) where n > 0 => n * 2 }.take(2)
```

This returns `[8, 14]`. The pattern extracts a reading, the guard tests it, and the projection transforms it. The consumer stops before examining 11.

## One conditional match

`if case Some(n) = value { use(n) }` evaluates the subject once. Bindings belong to the successful branch. It accepts the same `else` and `else if` forms and has the same branch result rules as ordinary `if`. A conditional without an else produces Unit.

`while case Some(n) = next() { use(n) }` evaluates its subject once per test, including the final failed test. Each successful iteration gets fresh bindings. A mismatch ends the loop. In contrast, the existing `for case` continues looking for a match in its traversal. Both forms accept the existing patterns, including tuples and named text patterns. Fatal errors propagate.

## One guarded arm

In an arm, `pattern where condition => body` tests the pattern first. On success it evaluates the Bool guard once with the bindings in scope. A false guard proceeds to the next arm. A guard can have the same effects as an ordinary expression in the surrounding context. A failed guard keeps any effects already performed. A thrown diagnostic propagates. The same arm syntax works in `match`, `matching`, `select`, and a project's own `arm` captures.

## Demand and effects

`xs.select { arm }` evaluates its receiver once and captures it. Each traversal requests a fresh upstream cursor. Each pull reads until the arm produces one value or the source ends. Later pulls on an exhausted cursor return None immediately. Traversing again reruns the guards and projections. `take(0)` never opens the cursor. A traversal over an infinite source can run indefinitely if no further item matches.

The existing eager collection operations retain their evaluation order. Changing them to lazy defaults would move callback effects in existing programs. The receiver form makes laziness explicit and reuses the same structural `Iterable` interface as `for`, `find`, `take` and `fold`. The implementation in [collections.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/collections.rl) uses ordinary Ravel closures. A caller needing a list can collect the view or use an eager operation.

The read-only checker still requires proof of cursor and callback effects. In particular, it currently rejects consuming a selection inside a read-only text-pattern projection even when its arm is pure. Ordinary traversal permits effectful arms.

## Delivery

Case01–07 and Select01–05 exercise scope, branch types, loop control, fatal matches, ordered guards, demand, fresh cursors and repeated exhaustion. The checked-image tests exercise round trips and the previous unguarded image shapes. The tidal causeway example consumes a selection directly with `min()`.
