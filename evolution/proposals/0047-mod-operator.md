# RE-0047 · The mod operator

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

Extracting a decimal digit and advancing to the next prefix uses two related integer operations.

```rl
fn digit(n) { if n == 0 { None } else { Some((n mod 10, n div 10)) } }
part 1 = unfold(1007, digit).reversed()  // [1, 0, 0, 7]
```

## Behavior

`a mod b` is an infix spelling of `a % b`. It shares the precedence and left associativity of multiplication and `div`. Its result is `a - b * (a div b)`, with floor division. A nonzero remainder has the sign of the divisor. A zero divisor raises the same arithmetic diagnostic as `%`.

The parser lowers both spellings to the same integer operation. Like `div`, `mod` is now a reserved word. Existing declarations using that identifier need a new name. Standard-library traversal uses the operator for circular buffer indices.

## Verification

Mod01 covers signed operands, arbitrary precision, precedence and associativity. Mod02 covers division by zero. Unfold01 exercises the digit example.
