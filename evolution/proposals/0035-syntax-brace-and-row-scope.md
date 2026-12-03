# RE-0035 · Resolve brace ownership and row scope

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

Parse trailing closure bodies using lexical shorthand ownership. A nested match arm or ordinary block can use its surrounding closure's shorthand argument. Use explicit parameters or parentheses to return a closure in a position where bare braces introduce a projection block.

An optional-head form can start with record-like literal tokens when no subject followed by a brace body is present. Calling a function returned by a syntax form with a trailing closure applies to that result. The hidden projection call keeps its own arguments.

Repeated row projections can read earlier captured values and the receiver. Evaluate those captures once before projecting rows. Reject capture names redeclared by a row. Check quoted delimiter balance at declaration time and report candidate starters for an unmatched row.

Rust retains token boundaries, binding/control scope, and diagnostics. Form names, row projections and domain values remain Ravel source. Conformance exercises headed and headless forms, shorthand in match blocks, calling syntax results, and repeated capture evaluation.
