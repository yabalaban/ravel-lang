# RE-0049 · Forward pipe

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

```rl
fn numeric_op(screen, op) { screen |> roll |> op |> unroll }
let twice = { $0 * 2 }
let double_screen = { $0 |> roll |> twice |> unroll }
```

## Behavior

The parser groups pipes from the left, below boolean operators. The lexer treats the two adjacent characters as a single token. A pipe at either end of a line continues the expression.

The prelude exports an ordinary two-argument function from the core function module. Its first argument is the value and its second argument is a unary callable. Evaluation runs the left expression, then the stage expression, then applies the stage, each exactly once. A factory call on the right produces the stage. A function on the left is an ordinary value and can be passed to a higher-order stage.

Use a closure to supply extra arguments or name a reusable composition. For example, `3 |> { scale($0, by: 2) }` and `let transform = { $0 |> first |> second }`. A piped tuple remains one argument. A stage can explicitly unpack it with `pair |> { combine(..$0) }`.

## Delivery

The kernel supplies the spelling and precedence. A library supplies the implementation with `fn |>(value, apply) { apply(value) }` and can forward the operator with a selective import. Pipe01–02 exercise screen operations, order of observable effects, precedence, tuple unpacking, function-valued inputs and rejection of a stage with incompatible arity.
