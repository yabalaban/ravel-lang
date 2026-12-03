# RE-0009 · Selective module re-exports

| | |
|---|---|
| Status | Accepted |
| First tagged release | Pending |

## Decision

A module can publish selected imports. This lets the prelude remain a single public entry point while collections, ordering, counters, grids and search live in separate source files.

```rl
export import { Counter, counter } from "./counter.rl"
```

An ordinary import is private. An exported import forwards the original binding, its associated variant constructors and any selected extension overload family. Re-export chains preserve the defining module for nominal identity. Import and duplicate-name checks apply at every hop.

## Compatibility and verification

Programs using the implicit prelude keep the same names. Hosts that compare qualified type names in tagged output must use the defining module after the split. For example, the identity of `Counter` moved from `std/prelude.rl::Counter` to `std/counter.rl::Counter`. The same rule applies to `Option`, `Direction` and `Edge` in their defining modules.

The [module conformance cases](../../scripts/conformance/projects.mjs) exercise chained re-exports, nominal identity and private imports.

[RE-0041](0041-default-module-visibility.md) makes declarations public by default and keeps selective re-exports explicit.
