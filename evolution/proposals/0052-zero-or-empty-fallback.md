# RE-0052 · Zero or empty fallback

| Status | First release |
|---|---|
| Draft with implementation | Pending |

A decimal screen should show one digit for zero. The digit generator naturally yields an empty list when its seed is zero.

```rl
fn unroll(n: Int) -> List<Int> {
    n.unfold { if $0 == 0 { None } else { ($0 mod 10, $0 div 10) } }.reversed() ?? [0]
}
```

The expression `x ?? y` evaluates x once. For an integer, zero selects y. For a collection, length zero selects y. Other values preserve x, including negative integers and lists containing zero. The right operand is evaluated only when selected. Both operands must have the same type. A general iterable needs a length operation to participate, so testing it never consumes its cursor. Structural length checks follow the same effect rules as other collection operators.

The operator associates from the right and binds below a range and above comparisons. Both native and Wasm execution use the same checked expression. Fallback01–05 cover construction, evaluation order, length witnesses, type errors and effects.
