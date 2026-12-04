# RE-0043 · Printing display text

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

`print("step \(n)")` lets an author inspect a loop that may fail before producing a part.

## Behavior

The prelude function `print(value)` sends the result of `display(value)` to the host once and returns Unit. A type's display extension controls its printed representation under [RE-0040](0040-output-protocols.md). Read-only callbacks and pattern projections cannot print.

The CLI emits each call to stderr with a terminating newline. This preserves the machine-readable stdout result and makes progress visible during execution. After a runtime failure, the final line of stderr contains the diagnostic.

The freestanding Wasm host buffers one string per completed call in execution order. A successful run or debug pause includes an optional `printed` array. A failed run includes it on the diagnostic at `error.printed`. No Wasm imports are required. Replaying to a new stop returns the full transcript to that point.

Rust embedders can stream each call with `eval::run_with_output`. Buffered diagnostics expose `printed`. Their optional `data` span is now boxed to keep recursive compiler and evaluator stack frames small.

## Verification

The output tests cover custom display, Unit, failure and read-only effects. The bootstrap parity checks exercise a Wasm runtime failure and debugger replay.
