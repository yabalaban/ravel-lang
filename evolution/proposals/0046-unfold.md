# RE-0046 · Unfolding a seed into a list

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

A screen can display an integer as a list of decimal digits. Each division emits the remainder and carries the quotient into the next step.

```rl
fn digits(n: Int) {
    if n == 0 { return [0] }
    let step = { k => if k == 0 { None } else { Some((k % 10, k div 10)) } }
    n.unfold(step).reversed()
}
part 1 = digits(1007)   // [1, 0, 0, 7]
```

## Behavior

The traversal module exports `unfold(seed, step)` and `seed.unfold(step)`. The entire receiver supplies the initial state, including when it is a collection. The step takes the current state and returns an Option. Each `Some((item, next_state))` appends one item in order. The first `None` completes the operation, so immediate termination produces an empty list. The item type can differ from the state type.

The eager result supports list operations such as reversal directly. The callback must eventually terminate for the call to return. [Lazy cycling](0045-lazy-cycling.md) supports open-ended traversal.

A callback may also use the general [optional return shorthand](0048-optional-returns.md).

## Verification

Unfold01 exercises both call forms, eager evaluation, termination on the seed, digit order, and a list-valued seed yielding text items.
