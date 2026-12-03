# RE-0037 · Correct type preservation and source boundary handling

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Type and binding invariants

Treat a computation that cannot return differently from a value whose type contains a nonreturning result. Compatibility with a diverging expression does not recur through invariant value types. When branches return functions with matching parameter types, join their result types. A branch with a normally returning function can no longer retain a nonreturning function type merely because the other branch has that type.

Check a hoisted local function body at its declaration scope. Forward users share its unresolved signature until the declaration is reached. They no longer select the declaration's lexical captures by triggering early checking.

Record the checked field or extension for each structural witness and its access module. Forwarding a constrained receiver checks the original operation's field visibility once the concrete receiver is known. Execution follows the selected evidence. Method evidence supplied by the caller remains subject to the existing method visibility rules.

## Parsing and spans

Reserve a contextual sum query's own delimiter while parsing its term. An inner ordinary `sum(xs)` call therefore cannot claim the enclosing `for`. An adjacent parenthesized ordinary call can take its trailing closure when the optional-head syntax form does not match the body. A successfully matched form still owns its body.

Preserve the source extent of grouped infix operands in the operation's span. Child nodes keep their diagnostic origins. Generated nodes can still carry provenance outside a synthetic parent's extent. Reject normalized paths that produce a drive-prefixed spelling, so a successful canonicalization can be applied again.

## Verification

Regressions cover both function-valued branch orders, mutable nonreturning function slots, lexical shadowing through forward references, structural witness forwarding across modules, the two parser cases, path normalization, and grouped diagnostic spans. Native and Wasm conformance use the same checked program representation.
