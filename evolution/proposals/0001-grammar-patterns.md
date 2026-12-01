# RE-0001 · Reusable text grammars in match patterns

| | |
|---|---|
| Status | Implemented |
| First release | [v0.1.0](https://github.com/yabalaban/ravel-lang/releases/tag/v0.1.0) |
| Record | Retrospective, based on the released specification and conformance tests |

[RE-0005](0005-pattern-keyword.md) revises the declaration keyword after v0.1.0.

## Motivation

A puzzle may first present a clean list of coordinates, then mix coordinates with instructions. The spelling of a coordinate and the shape of its captures should stay consistent as the input gets more varied.

## Shipped behavior

A grammar is a value. Use it in a whole-text parse, in a scan for nonoverlapping fragments, or in a match arm. The pattern `point(p)` tests the entire subject string and, on success, binds its captured record to `p`.

```rl
let point = grammar { x=int "," y=int; }
let read_x = match {
    point(p) => p.x;
    _ => 0;
}

part 1 = "01,2".parse { point }.x
part 2 = read_x("01,2oops")
```

This program returns **1** and **0**. The suffix prevents the second string from matching the grammar. The wildcard arm handles that input. Removing the wildcard makes the call fail at run time. Whole-text `parse` on the same malformed string produces a parse diagnostic. A fatal error in a grammar projection propagates through a pattern.

## Trade-offs

An explicit parser call works well when every input must have the same shape. Inside ordered match arms, an ordinary grammar mismatch needs to allow the next shape to be tried. Using the grammar directly as a pattern supports that distinction while keeping capture names and types in one declaration. Arm order is observable and fallback behavior is explicit.

## Release evidence

- [Pattern selection and grammar captures in the v0.1.0 specification](https://github.com/yabalaban/ravel-lang/blob/v0.1.0/SPEC.md#6-pattern-selection)
- [Recognition tests in the released engine](https://github.com/yabalaban/ravel-lang/blob/v0.1.0/engine/tests/recognition.rs)
- [Native and browser/Wasm conformance cases](https://github.com/yabalaban/ravel-lang/blob/v0.1.0/scripts/conformance/projects.mjs)
