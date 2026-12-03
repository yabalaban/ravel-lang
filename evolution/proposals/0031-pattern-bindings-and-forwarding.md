# RE-0031 · Pattern bindings, forwarded clauses and empty argument expansions

| | |
|---|---|
| Status | Draft with implementation |
| Decision | Pending |
| First release | Pending |

## Motivation

A named match can create a closure with private mutable state. Generalizing the closure because the subject is a literal lets one cell hold values of incompatible types.

```rl
fn make() {
    var cell = None
    { x =>
        let old = cell
        cell = Some(x)
        old
    }
}
let factory = match { _ => make(); }
expect factory(f) = 0
let first = f(5)
let second: Option<Bool> = f(true)
```

The last call must fail type checking. Previously it produced `Some(5)` with the static type `Option<Bool>`.

## Proposed behavior

- In `let` and `expect`, names under a named match or grammar application bind computed results. Keep those bindings monomorphic, including nested destructuring. Independent siblings can still generalize. Restricting the entire pattern would reject unrelated polymorphic values.
- Check the number of constructor payload patterns before comparing the constructor’s result type with the subject. A constructor such as `A(Int)` always needs one payload pattern, even when the subject is the function `A` itself.
- A form such as `syntax choose [expr] { "cases" arms=match_arms => arms; }` directly forwards its sole captured rule list. Literal tokens preserve caller control flow and grammar polymorphism. A receiver or additional capture still requires the ordinary projection call and its evaluation order.
- Under [RE-0030](0030-function-calls-and-closures.md), `identity(4, ..{extra: next()})` evaluates `next()` once and passes only `4` to a unary declaration. The same rule applies to a zero-parameter declaration.

## Compatibility and verification

Programs that reuse a computed result at conflicting types or omit required payload patterns now fail at compile time. Prefixed direct matches target the caller’s function, loop and collection. Extra-only unpacks no longer cause spurious arity errors. The shared checker and syntax lowering serve both native and Wasm execution without a host interface change.

Regression cases in `engine/tests/typing.rs`, `engine/tests/source_match.rs` and `engine/tests/evaluation.rs` cover the rules above, including side effects of additional captures and discarded fields.
