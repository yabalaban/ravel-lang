# RE-0017 · Type-owned ordering and unwrap

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

A type can supply its ordering with one positional operation.

```rl
type Card = { value: Int, id: Int }
extension fn before(self: Card, _ other: Card) { self.value < other.value }
```

A list of these cards works with `min()`, plain sort and an `Iterable<Comparable>` parameter. The comparison should be a strict weak ordering. Cards of the same value retain encounter order in a stable sort. Their structural equality and hash keys still include both fields. Operands evaluate left to right, and each comparison calls one method. The checker includes the method's effects when proving read-only code.

Postfix `value!` calls `value.unwrap()`. The source Option method returns the payload of Some and fails on None. Project types may supply the same zero-argument operation. An implicit call reporting a standard-library requirement failure points to the postfix expression.

Bounds21–22 and Core01–03 cover ordering, effect checking, generic unwrapping, the diagnostic location and dense-only indices. Existing source syntax and tagged host values are preserved.
