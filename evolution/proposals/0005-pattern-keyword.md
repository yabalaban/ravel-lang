# RE-0005 · Introduce text recognizers with `pattern`

| | |
|---|---|
| Status | Accepted |
| Revises | [RE-0001](0001-grammar-patterns.md) |
| First tagged release | Pending |

## Motivation and decision

A puzzle author can name a small text pattern, embed it inside another, or use its captures in a match arm. Use `pattern` for the expression that creates this reusable value.

```rl
let point = pattern { x=int "," y=int; }
part 1 = "3,5".parse { point }.x
```

This program returns **3**. The name `format` also describes a complete input layout. `pattern` covers recognizers for smaller fragments and match arms as well.

## Compatibility and verification

Replace the v0.1.0 introducer `grammar { … }` with `pattern { … }`. Rename existing identifiers spelled `pattern`, which is now reserved. The former keyword `grammar` is available as an identifier. The value has type `Grammar<T>` and recognition failures use the existing diagnostic categories.

[Pattern01–03](../../scripts/conformance/projects.mjs) cover the new keyword, the retired declaration spelling and the newly reserved identifier. [Recognition tests](../../engine/tests/recognition.rs) exercise parsing, scanning and capture matching.
