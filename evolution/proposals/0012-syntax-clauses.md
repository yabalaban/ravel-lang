# RE-0012 · Delimited syntax clauses

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

A project or library module can introduce a token grammar and use it immediately. The sequence and projection notation follows text patterns. Token captures use the language parser for identifiers, expressions and match arms.

```rl
export syntax matching {
    choose=arm => choose(Some, () => None);
}
let xs = [None, Some(7)].filter_map(matching { Some(n) => n + 1 })
```

The result is `[8]`. The library owns the behavior on a match and a miss. A different form can consume the same arm with different callbacks. The compiler emits ordinary calls, closures and match expressions. Each projection is a lexical function in the declaring module. Capture expressions execute at the invocation, with caller source spans. This provides hygienic names and once-only argument evaluation through existing function semantics.

The [specification](../../SPEC.md#module-defined-syntax) gives clause selection, evaluation order and module visibility. The keyword `syntax` is reserved. Selective imports also work for syntax with the same spelling as a value. The bootstrap grammar supports named braces. General statement templates and undelimited operators remain part of [RE-0008](0008-library-syntax.md).

[Syntax01–09](../../scripts/conformance/projects.mjs) exercise local definitions, imports through a facade, lexical capture, ambiguous prefixes, nested grammar delimiters and diagnostics. The prelude implementation lives in [collections.rl](https://github.com/yabalaban/ravel-lang/blob/0367fe06920917acc2f6d7fe85b4748ebad9724f/std/collections.rl).

## Receiver forms, blocks, places and repeated clauses

`syntax matches(text) { rule=pattern => ...; }` defines `text.matches { ... }`. It evaluates the receiver first. A `pattern` capture consumes the remaining body as one text recognition sequence, retaining its lexical bindings and source spans.

A `block` capture accepts a braced body and passes a zero-argument function. The projection controls when and how often to call it. A `place` capture passes an updater. Calling `slot(step)` reads the current slot, applies the supplied unary function and writes its replacement. Keys evaluate when the form captures the place. Read and write effects happen when the projection invokes the updater.

A final `rows=many { ... }` capture collects the projections of zero or more token clauses in encounter order. Each repeated clause starts with a literal or with an expression followed by a distinguishing literal. Balanced delimiters protect punctuation inside nested expressions. Each row must consume tokens, and each projection has the same result type. Graphs use this facility to distinguish an isolated vertex from an edge. Cases Syntax10–17 and Graph01–03 exercise these rules.
