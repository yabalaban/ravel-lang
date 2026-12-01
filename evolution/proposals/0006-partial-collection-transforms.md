# RE-0006 · Partial transformations over collections

| | |
|---|---|
| Status | Accepted |
| Decision | Source-defined callback and matching form |
| First release | Pending |

## Motivation

A log mixes coordinates with unrelated lines. A solution needs the x coordinate from each matching line, in input order. Ravel already expresses the one-off operation directly.

```rl
let point = pattern { x=int "," y=int; }
let xs = collect { for case point(p) in readings { yield p.x } }
```

## Library design

Give collections a `filter_map` operation that calls its argument once per item. A `Some(value)` appends that value. A `None` skips the item. The loop, match and option constructors already exist.

```rl
export extension fn filter_map(self, _ transform) {
    collect {
        for item in self {
            match transform(item) {
                Some(value) => { yield value };
                None => ();
            }
        }
    }
}
```

The [delimited syntax clauses](0012-syntax-clauses.md) let `matching` construct the callback:

```rl
let x_coordinate = matching { point(p) => p.x }
let xs = readings.filter_map(x_coordinate)
```

The resulting callback behaves like `match { point(p) => Some(p.x); _ => None; }`. It binds `p` in the arm expression through Ravel's ordinary pattern checker. This requires a syntax definition to capture a complete match arm, including its bindings. The same expansion could handle variant and tuple patterns.

## Alternatives and verification

Use `for case` for a single loop. A named callback is useful when several collections share the same extraction. Try the ordinary callback before deciding whether the shorter block earns its place.

For `["3,5", "noise", "8,1"]`, both forms should produce `[3, 8]`. They should also agree for empty input, repeated matches, and an error raised by a capture projection. Only an ordinary mismatch skips an item.
