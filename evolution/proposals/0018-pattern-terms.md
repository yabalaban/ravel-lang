# RE-0018 · Library-defined pattern terms

| | |
|---|---|
| Status | Draft, implemented on the native path |
| First release | Pending |

A module can name a text format and leave the element pattern to its caller.

```rl
syntax csv { field=pattern => pattern { sep(",") { field }; }; }
part 1 = "1,2\n3,4".parse { lines { csv { int } } }
```

The result is `[[1, 2], [3, 4]]`. The compiler resolves `csv` through the same syntax namespace as `lines`. Export and import either form using the ordinary module rules.

## Semantics

A syntax invocation in a text sequence must produce a `Grammar<T>`. When recognition reaches the term, its read-only projection constructs the grammar and matches it at the current position. The term captures one value of type `T`. Its grammar inherits the enclosing prefix or whole-region mode, resource coordinates and recursion guard. A mismatch can select the next alternative. A fatal projection error propagates.

A receiver form takes the spelling `name(expression) { ... }` inside a pattern. For example, `sep(delimiter) { int }` reads an immutable text binding from the caller. Without a following brace, a named grammar followed by a parenthesized sequence retains its original meaning.

## Compatibility and verification

The bundled library supplies the existing repetition, line, section and word spellings. Custom preludes using these forms must export them. Separators can now be expressions. An empty separator produces a requirement error when the term executes. Earlier versions rejected an empty literal during parsing.

The compiler retains typed sequences, lexical capture, ordered alternatives, bounded matching and diagnostics. The private cursor operations expose byte positions only at Unicode scalar boundaries. All seven combinator policies live in [patterns.rl](https://github.com/yabalaban/ravel-lang/blob/c9c1343/std/patterns.rl).

Native cases PatternTerm01–06 cover imports through a facade, nesting, blank sections, separator commitment, recursion, type checking and effects. The engine recognition tests cover whole-region alternatives, CRLF and original resource spans.
