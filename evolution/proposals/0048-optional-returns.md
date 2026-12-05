# RE-0048 · Optional function returns

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

A lookup can return a value as soon as it finds one and signal absence on exhaustion. Repeating the constructor on every successful exit obscures the search.

```rl
fn first_even(xs: List<Int>) -> Option<Int> {
    for x in xs { if x mod 2 == 0 { return x } }
    None
}
```

## Behavior

A function, extension or closure can establish its optional result through an annotation, a known callback signature, or another return path. At each explicit or tail return, the checker passes an existing value of that Option type through, or wraps a matching payload in one Some. Return-position conditionals and matches are checked branch by branch. The checker records the constructor's nominal identity at the particular return site. Each result expression runs once. A failing expression still propagates its diagnostic.

Ordinary arguments, assignments, list elements and intermediate expression joins keep their existing type rules. A function with plain integer exits continues to infer Int. A written unit value can supply an optional Unit payload. Empty fallthrough still has type Unit. An unresolved value that could itself be the whole optional result retains the existing pass-through interpretation. An explicit payload type on its parameter removes that ambiguity.

## Compatibility and verification

Explicit constructors remain available, including Some(None) for nested absence. A supplied callback that is already bound to a function value keeps its inferred signature. ReturnOption01–04 cover annotations, mixed exits, nested options, callback contexts, bad payloads and ordinary argument checking. Both execution targets use the same checked return sites.
