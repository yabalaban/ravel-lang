# RE-0054 · Repeating a state transition

| Status | First release |
|---|---|
| Draft with implementation | Pending |

```rl
part 1 = repeat(1, { $0 * 2 }, stop: { (round, _, _) => round == 3 })
```

This evaluates to 8. The prelude exports `repeat` from `std/core/function.rl`. Given a seed of type S, the step maps S to S. The stopping predicate takes the one-based round, previous state, and next state and returns Bool. Each round runs the step once and then the predicate once. The accepted next state is the result, including when the first round stops.

Repeat01 checks the values supplied to each callback, the order of iteration, first-round termination, and a set whose size stabilizes.
