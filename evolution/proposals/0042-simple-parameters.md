# RE-0042 · One name per parameter

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

```rl
fn difference(a, b = 1) { a - b }

part 1 = difference(5, 2)
part 2 = difference(b: 2, a: 5)
part 3 = difference(..{ a: 5, b: 2 })
```

All three calls produce 3. Previously an author could also hide a binding from named calls or require a separate external label. Callers had to look up which convention each function used.

## Proposed behavior

A simple parameter has one name. The body uses that name and a direct caller can use it as a label. The same rule applies to extensions after the receiver. A standalone wildcard and a destructuring pattern each take one positional argument. Storing the function or bound method in a variable still gives a positional function value of full arity.

Resolve a shortened method against the full declaration. Positional arguments fill leading slots. Names select the remaining slots in any order. Match the resulting slots in declaration order while evaluating the arguments in source order. Thus `xs.sort(f)` and `xs.sort(key: f)` select the same overload. Use `xs.sort(first: 2)` to omit the key. The rule applies to structural witnesses and statically known unpacking too.

## Alternatives and trade-offs

Keeping separate labels would let a library rename bindings privately. With one name, renaming a public parameter affects named callers and record unpacking. Authors can introduce a local binding inside the body when they need a different internal name.

## Compatibility and verification

This revises [RE-0010](0010-argument-labels.md), [RE-0030](0030-function-calls-and-closures.md), [RE-0032](0032-extension-call-resolution.md) and the library examples in [RE-0039](0039-standard-library-layers.md). Remove the prefix from `_ x`. For `by key`, keep `by` and rename references to `key` in the body. Both old prefixes are syntax errors. Defaults, argument evaluation, tuple and record unpacking, and host APIs keep their existing rules.

## Decision and delivery

Implemented on the development branch. [Labels01–24](../../scripts/conformance/projects.mjs) exercise the call rules and migration errors on native and Wasm. [Editor checks](../../scripts/check-completion.mjs) cover local bindings, signatures and label insertion. Release pending.
