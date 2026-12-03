# RE-0041 · Public module declarations by default

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

Most standard library declarations form the module API. Marking the smaller set of helpers makes the boundary easier to see.

```rl
local let step = 2
var ticks = 0
fn advance() { ticks += step }
```

A caller can import `advance` and `ticks`. After `advance()`, the caller observes 2. Importing `step` or assigning to the imported `ticks` fails during checking.

## Proposed behavior

Top-level `let`, `var`, `fn`, `extension fn`, `type`, `concept`, `syntax` and `syntax fragment` publish their names unless prefixed with `local`. A binding pattern publishes its bound names together. Constructors travel with the type, as do its public methods. Overloads share visibility. Opaque fields remain private. Block bindings are lexical. Visibility modifiers on expressions, parts, block bindings and repeated modifiers are syntax errors. An explicit `export` on a declaration still means public.

Ordinary imports stay private. A facade uses `export import { advance, ticks } from "./counter.rl"` to forward selected names. Imported variables share their owner's cell with read-only access through each import or re-export. The standard prelude remains an explicit list of re-exports.

## Alternatives and trade-offs

Making ordinary imports transitive would publish dependencies accidentally and allow routine dependency edits to cause name collisions in callers. Copying the initial value of an imported variable would make it diverge from the value seen by its own module's functions.

## Compatibility and verification

This revises [RE-0009](0009-module-reexports.md), [RE-0011](0011-type-owned-methods.md) and [RE-0039](0039-standard-library-layers.md). Add `local` to formerly private declarations before publishing an existing module. Rename uses of the newly reserved word `local`. Remove redundant visibility prefixes on public declarations. Module initialization order, resource resolution and host calling conventions do not change.

## Decision and delivery

Implemented on the development branch. [Visibility01–06](../../scripts/conformance/projects.mjs) cover public names, read-only imports, private helpers and invalid modifiers on native and Wasm. [Editor checks](../../scripts/check-completion.mjs) verify completion and highlighting. Release pending.
