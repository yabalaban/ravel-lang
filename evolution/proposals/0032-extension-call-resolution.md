# RE-0032 · Resolve extension calls and structural witnesses together

| | |
|---|---|
| Status | Draft with implementation |
| Decision | Pending |
| First release | Pending |
| Parameter syntax | Revised by [RE-0042](0042-simple-parameters.md) |

## Motivation

A direct counter call can select the unlimited form of `most_common()`. A structural wrapper previously resolved only the full signature, so the same call failed.

```rl
fn top(counter) { (counter.most_common(), counter.most_common(1)) }
part 1 = top(counter([1, 2, 1]))
```

The two calls select different declarations on the same receiver. A structural witness for one shape cannot substitute for the other.

## Behavior

The checker resolves reduced overloads for ordinary extension calls and when a structural receiver becomes concrete. Structural witness keys include the requested labels and arity. Multiple distinct call shapes can coexist on a concept. A call that matches multiple promised shapes fails as ambiguous.

The ordinary binder arranges source-order arguments for the chosen declaration. A witness supplies an argument plan when it needs to reorder slots or supply defaults. The evaluator uses the checked selector and argument plan. It evaluates each explicit argument once in source order. It no longer reselects reduced overloads from raw syntax. Bound method values still expose the full positional signature. Callable fields retain precedence.

Known receiver calls can select a reduced form through a statically typed record unpack, including `xs.sort(..{first: 2})`. The selected declaration’s ordinary binder still checks duplicate fields, extra fields, required arguments and positional order. A fully inferred structural call requires explicit slots so its witness signature can be inferred. The special reduced forms still come from trusted library source declarations.

## Verification

The `Resolution` conformance cases cover inferred and explicit structural calls, multiple shapes for one receiver, reordered side effects, omitted defaults, and reduced calls using record unpacking. Existing cases cover callable fields, nominal ownership, imported methods, bound methods, and argument order. Run both the native and Wasm conformance paths.
