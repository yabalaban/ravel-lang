# RE-0033 · Check coverage for matches and bindings

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

An ordinary match and a first-class matcher cover all possible values of the checked subject. The checker analyzes closed constructors, nested tuple and variant payloads, Bool, Unit and list shapes. Guarded arms other than literal true do not establish coverage. An active or open pattern can still participate in an ordered match with an explicit fallback. Diagnostics show a missing case.

Ordinary `let` and function parameters require irrefutable patterns. Use `expect` when a failed binding should abort, and `if case`, `while case`, or `for case` for selection. Both source-defined match spellings and the prelude match use checked coverage.

Conformance tests exercise nested products, guarded arms, missing variants, refutable explicit assertions, and rejected binding/parameter patterns. The assembly and paper-fold examples show migration to total matching and explicit failure respectively.
