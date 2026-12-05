# RE-0053 · Conditional value selection

| Status | First release |
|---|---|
| Draft with implementation | Pending |

```rl
part 1 = choose(0, 8, 3)   // 3
part 2 = choose(-2, 8, 3)  // 8
```

The prelude exports `choose` from `std/core/function.rl`. Its condition is a Bool or Int. True and nonzero integers select `yes`. False and zero select `no`. The two alternatives and the returned value share a type inferred by the checker.

As with any ordinary function, the caller evaluates the arguments once in source order. Both alternatives can be zero-argument closures. Calling the selected closure runs just its body. Existing `if` expressions also support conditional execution.

The private scalar test in the core intrinsics module accepts Bool and Int. Choose01–03 cover both types of condition, evaluation order, named arguments, closure selection, and invalid operand types.
