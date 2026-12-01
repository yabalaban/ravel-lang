# RE-0003 · Seeded left fold

| | |
|---|---|
| Status | Accepted |
| Implementation | [Ravel prelude](../../std/prelude.rl) |
| First tagged release | Pending |

## Motivation and decision

Turning a dial through a list of instructions requires carrying its position into the next step. Both puzzle answers can be accumulated alongside it. Adopt `turns.fold((50, 0, 0), advance)` as a source-defined standard-library extension.

## Behavior

For a receiver of items of type `T`, the seed determines the state type `S`. The callback takes two arguments in the order `(state, item)` and returns the next state of type `S`. Fold visits items in ordinary loop order. Empty input returns the seed. A failing step stops at its first error. The [library contract](../../SPEC.md#current-prelude-additions-since-v010) specifies the evaluation rules.

## Alternatives and verification

A loop with a mutable binding expresses this operation directly. A `collect` loop also lets the author inspect intermediate states, at the cost of storing them. An explicit seed makes empty input meaningful and lets a tuple accumulate a sequence of turns.

The [dial example](../../examples/dial-rotations/) and [conformance projects](../../scripts/conformance/projects.mjs) exercise the operation in native and Wasm hosts. The v0.1.0 compiler can run this extension when supplied the [fold-era prelude at `9a5952a`](https://github.com/yabalaban/ravel-lang/blob/9a5952a/std/prelude.rl). For the current prelude, use the matching compiler built from `main`.
