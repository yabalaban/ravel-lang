# RE-0030 · Function calls and closure parameters

| | |
|---|---|
| Status | Accepted |
| Author | yabalaban |
| Decision | Direct calls have named arguments and defaults, with positional function values |
| First release | Pending |
| Parameter syntax | Revised by [RE-0042](0042-simple-parameters.md) |

## Motivation

Tuple sort keys should read like the projection they perform. A direct call should also accept named arguments for readability and positional arguments for concise calls.

```rl
ranges.sort(key: { $0[1] })
ranges.sort(key: { ((_, hi)) => hi })
```

## Closures

A closure is a brace-delimited body. Its explicit signature starts with a single parameter or a parenthesized parameter list and an arrow. `{ (a, b) => a }` takes two arguments. `{ ((a, b)) => a }` takes one tuple. This parameter grammar also applies when a closure trails a call. Use `_` for a tuple slot the body ignores.

Shorthand parameters in a brace expression start at `$0`. Their count is the highest index used in that closure plus one. Nested closures have their own parameters. Write `{ () => expression }` to declare zero parameters explicitly. Tuple subscripts take zero-based nonnegative integer literals and return the type of the chosen slot. The checker rejects indexes outside the tuple's arity.

The standard library retains recognition-specific effect checks internally. Public callback parameters use ordinary function types.

## Function calls

A plain declaration parameter can be supplied positionally or by name. Bind positional arguments from left to right and named arguments by label in any order. Evaluate argument expressions once in source order. An explicitly positional parameter uses `_ local`. An explicitly named-only parameter uses `label local`.

```rl
fn difference(a: Int, b: Int) { a - b }

difference(8, 3)
difference(b: 3, a: 8)
difference(..(8, 3))
difference(..{ b: 3, a: 8, origin: "input" })
```

Tuple unpacking expands positional arguments. Record unpacking expands named arguments and can ignore fields outside the signature when the record supplies all required parameters that remain unbound at that point. A field that binds an already bound parameter is a duplicate. Regular named arguments must name a declared parameter. Method unpacking requires a known method signature. Calls through unresolved structural receivers still infer a requirement from the supplied call shape. Library extensions with reduced call forms still select those forms by their declared call shape.

Evaluate default expressions when their function declaration executes, in its enclosing scope. A call that omits an argument must come after that default is initialized. A default that requires a call argument can be a closure that receives that argument explicitly. Re-exporting a declaration preserves its call interface. Storing a function in a binding creates a positional callable with its full arity. Its declaration labels and defaults are unavailable through the binding.

This decision revises [RE-0010](0010-argument-labels.md) and the public callback annotations in [RE-0016](0016-callback-and-host-contracts.md). Existing sources using bare arrows adopt brace closures.

## Verification

Exercise direct calls, imports, aliases and extensions through the native and Wasm runners. Check out-of-order call arguments with observable effects, positional tuple and named record unpacking, and failures for duplicate or missing arguments. Verify that a shorthand projection and the corresponding tuple pattern agree.
