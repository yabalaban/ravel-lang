# RE-0045 · Lazy cycling

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

A circular walk can visit positions by applying a step until it returns to its starting point. A repeating collection can supply items until a consumer has enough. Both operations fit the existing pull-based Iterable contract.

```rl
let walk = cycled(0, next: { p => (p + 2) % 6 }, stop: { p => p == 0 })
part 1 = walk.take(10)             // [2, 4]
part 2 = [4, 7].cycled().take(5)   // [4, 7, 4, 7, 4]
```

## Behavior

Each traversal of the state generator starts with its own copy of the seed. Each pull computes one successor and tests it before yielding. The seed itself requires no test. A successor equal to the seed is an ordinary candidate. Supplying a stop predicate makes returning to the seed a possible termination rule.

The collection method repeats any Iterable in traversal order. It requests a fresh source cursor for each lap and finishes if a lap is empty. This uses constant additional storage and runs the source traversal again on each lap. An infinite source stays on its first lap.

Both forms exclude the first candidate satisfying the optional predicate. Once exhausted, further pulls return None without invoking callbacks or reopening the source. Omitting the predicate permits unbounded traversal. Consumers such as `take`, `find`, and a loop with `break` can end their traversal early.

## Verification

Cycled01 and Cycled02 exercise independent cursors, callback counts, optional stopping, Unicode text, custom iterable laps and empty inputs. Both operations live in the traversal module and are available from the prelude.
