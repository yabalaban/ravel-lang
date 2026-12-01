# Ravel implementation plan

The goal is for ordinary Ravel modules to define types, operations and syntax that work with the standard library. The compiler resolves structural requirements and expands syntax into a small set of checked operations shared by the native evaluator and the Wasm runtime.

The first deliverable is deliberately small. A user defines a generic `Batch<T>` and a traversal in a project module. Existing `fold` then works on it. The next deliverable exercises the other half of the design: a module defines a small syntax form and uses it immediately, with useful errors at the call site.

## Native checkpoint

The release CLI passes 232 conformance projects and the workspace passes 63 Rust tests. The compiled-program round trip covers structural iteration, indexed updates, derived sort, graph construction, pattern syntax and query lowering. The completion fixtures pass against the same stdlib sources.

```rl
constraint Sortable { Iterable<Comparable> }
fn ordered(_ xs: Sortable) { xs.sort() }
```

The same definition sorts a list and a user-defined traversal. Project types can also supply a comparison. The prelude uses constraints for size, iteration, ordering, hash keys and lookup. Syntax clauses in the library define ordering, partial matching, graph literals and the parse and scan suffixes.

A native bounded-sort spot check compared this checkout with `7b22a80` on macOS arm64. Both versions retained the correct top 16 and evaluated the key exactly once per input. With 1,000 and 10,000 range items, peak process RSS was 4.84 and 4.81 MiB on the baseline, and 5.48 and 5.63 MiB on this checkout. The single 10,000-item runs took 0.13 and 0.15 seconds respectively, including compilation and startup. These process figures include the compiler and standard library.

The browser compiler, emitted Wasm and installed VS Code workflow still need verification on this revision.

[RE-0019](proposals/0019-stdlib-modules.md) records the module reorganization, private native bindings and the additional collection and graph operations.

[RE-0020](proposals/0020-stdlib-review.md) records the native review, the resulting contracts and the remaining optional designs.

[RE-0021](proposals/0021-pattern-selection.md) adds conditional patterns, guarded arms and lazy selection. [RE-0022](proposals/0022-graph-arcs.md) defines ordered graph arc enumeration.

## Starting point

Named records, variants and recursive generic types already work. At the planning baseline, the checkout had a split prelude, module re-exports and the accepted [pattern keyword](proposals/0005-pattern-keyword.md). At that point structural constraints, project-defined receiver methods, user-defined syntax and `filter_map` were proposals.

Use [RE-0007](proposals/0007-structural-constraints.md) as the operation-by-operation stdlib inventory and [RE-0008](proposals/0008-library-syntax.md) as the expression inventory. Update the relevant evolution proposal and index when a design decision is made. Record a separate proposal for breaking call-label rules.

## Implementation checklist

### 1. Establish the baseline and call rules

- [ ] Review the local prelude split, re-export semantics, keyword migration and editor packaging as separate changes. Add an evolution record for re-exports and the observable changes to module-qualified type identities. Verify the same stdlib sources reach the CLI, browser and VS Code.
- [x] Decide the parameter grammar. Recommended: `fn take(_ xs, first n: Int)` accepts `take(ids, first: 3)`; a bare parameter name requires its label. Specify receivers, destructured parameters, higher-order function values, and order of evaluation. Decide separately how omitted values and existing short forms such as `sort(first: 3)` work.
- [x] If strict labels are adopted, update declaration parsing, call checking, overload selection, completion signatures, the standard library and existing programs together. Document the source migration.

The native CLI exercises the split sources, re-exports and strict labels. Editor signature fixtures pass. Artifact verification for the browser and VS Code is pending. See [RE-0009](proposals/0009-module-reexports.md) and [RE-0010](proposals/0010-argument-labels.md).

**Done when** a fresh checkout passes the existing release checks and executable examples establish the accepted and rejected call forms. Milestones 2–4 can use existing labels while the label decision is pending.

### 2. Allow types to supply their own operations

- [x] Reuse existing record and variant declarations. Permit receiver methods in the declaring module of a nominal type. Specify visibility, conflicting methods, field precedence and bound method behavior.
- [x] Carry the declaring module and method identity through imports, re-exports and compiled programs. Keep the rule that only trusted stdlib code can call private storage primitives.
- [x] Test two unrelated types with the same method name and a user type imported by another module.

The native CLI exercises the method rules in [RE-0011](proposals/0011-type-owned-methods.md). Cross-target execution is pending.

**Done when** a private implementation helper and a public receiver method work on a user-defined type on native and Wasm, with no registration of its name in Rust.

### 3. Implement structural constraints

- [x] Define a minimal requirement language for an operation's receiver, parameters and result. Specify how a result determines an item type and how requirements compose. Start with `Iterable` and `Countable`.
- [x] Extend inference to collect requirements from a generic body and to check a body against explicitly declared bounds. Resolve from concrete built-ins or visible type-owned operations. Diagnose missing, ambiguous and circular evidence at the relevant expression.
- [x] Represent selected operations in the checked program. A compiler implementation can pass a resolved function or specialize the call. Verify imported, bound and higher-order operations survive emission and execution.

[RE-0013](proposals/0013-structural-parameters.md) records the accepted rules. Native cases Bounds01–16 and the compiled-image round trip exercise checking, dispatch and serialization.

**Done when** a custom type satisfies a requirement with no conformance declaration, and a generic definition promising only iteration is rejected if its body also calls `len()`.

### 4. Ship one complete traversal

- [x] Specify the iterator operation, exhaustion, evaluation order, snapshot semantics and effects. The draft candidate is `iter() -> fn() -> Option<Item>`.
- [x] Supply built-in traversals for lists, sets, maps, text and ranges. Map iteration produces pairs; map membership checks keys. Preserve encounter order and Unicode scalar traversal.
- [x] Route `for` and `for case` through the resolved traversal. Exercise a project-defined list wrapper and a tree traversal with no known length.

Native cases Iter01–07 cover this milestone. Wasm execution remains pending.

**First release-sized milestone:** `Batch<Int>` works with `for`, `map` and `fold` on both targets. The tree traversal can stop early, and mutating the original list during a loop preserves its specified snapshot.

### 5. Generalize the collection library

- [x] Express `map`, `filter`, `fold`, `adjacent_pairs` and integer `sum` over iteration. Rewrite `zip` with two traversals and `windows` with a rolling buffer. Specify which cursor `zip` advances first on unequal lengths.
- [x] Add equality, ordering and hash-key requirements where the algorithms use them. Cover `contains`, `min`, `set`, `to_set`, `count_distinct_by` and `counter`. Keep dense integer indices distinct from size.
- [x] Generalize full and bounded sort. Require ordering on the projected key for keyed sort. Preserve stable ties, zero key evaluations for a zero limit and one per item for positive limits. Keep bounded top-N storage.
- [x] Evaluate [RE-0006](proposals/0006-partial-collection-transforms.md) by implementing the ordinary `filter_map` callback first. Its syntax shorthand belongs in milestone 7.

**Done when** a finite unsized traversal sorts, an unordered record sorts by an integer field, and hashable unordered keys still work in a counter.

### 6. Generalize lookup, mutation and domain types

- [x] Separate lookup, membership, default-on-miss and writable subscripts. Specify mutable receivers and nested storage updates, including receiver and key evaluation exactly once.
- [x] Define counter lookup in Ravel. Keep missing counts at zero without inserting a key. Reject writes and mismatched key types. Remove qualified-`Counter` branches in both the checker and evaluator.
- [x] Express list and set mutators over storage operations. Audit `engine/src/builtins.rs` and its checker signatures together. Document each remaining primitive and the storage, scalar or host guarantee it supplies.
- [x] Move eligible grid construction, coordinate and search operations to source. Cover rectangularity, bounds and equal-cell searches. Preserve stored graph vertex/neighbor order and isolated vertices.
- [x] Keep direction methods, ranking, BFS, Dijkstra and path reconstruction in Ravel. Replace function-name-specific callback restrictions and type-name-specific printability rules with general effect and representation rules. Check grid/graph encodings against the host contract.

[RE-0014](proposals/0014-structural-subscripts.md) records native subscript and grid coverage, the remaining storage primitives and their contracts. Grid construction enforces rectangular storage at the Rust boundary.

[RE-0016](proposals/0016-callback-and-host-contracts.md) removes the search-specific checks for callback effects and printable results.

**Done when** a second user-defined indexed type works through the same mechanism as `Counter`, nested mutable updates retain value semantics, and search diagnostics and results match the reference cases.

### 7. Build scoped syntax expansion

- [x] Implement the smallest bootstrap grammar for a named, delimited `syntax` declaration. Specify declaration order, imports/re-exports and conflicts with calls, trailing closures and record literals.
- [x] Capture identifiers, expressions and complete match arms first. Add blocks and writable places as concrete consumers require them. Keep a captured arm's binders in scope in its body.
- [x] Expand to spanned syntax trees before ordinary checking. Give introduced locals fresh identities, resolve helpers in the defining module, and preserve caller bindings, module origin, effects and debugger source locations.
- [x] Implement `matching { … }` in a Ravel module. Then try the proposed `order { … }` with a modifier supplied by its caller. Decide the public ordering API after testing stable ties, composition and key evaluation counts.

Native cases Syntax01–09 exercise delimited clauses, imports, lexical projection helpers, caller capture spans and the source-defined `matching` form. Rank01–03 cover ordering syntax and stable comparison equivalence. Syntax10–17 cover block, place, pattern and repeated captures, including receiver forms. Cross-target verification remains open.

**Done when** an ordinary project can declare a form and use it on the next line, and malformed or ill-typed input points to the offending caller token. Milestone 7 can start after the module baseline; its parser and expansion work is independent of the collection migrations.

### 8. Move expression forms out of the evaluator in batches

- [x] Start with `any`; then migrate `all`, `count` and `sum` queries. Add a parser hook or specify a breaking replacement for the existing unbraced syntax. Preserve binding, early exit, empty identities and conditional evaluation.
- [x] Lower unwrap, eligible operators, membership, ranges and short-circuit booleans. Handle lazy subscript defaults and compound assignment with the place semantics from milestone 6.
- [x] Lower `collect` and `yield` to scoped builders. Test nested collectors and control transfers across loops and functions. Lower graph/digraph forms once the source builder is ready.
- [x] Review list/map literals, named matches, trailing closures and resource syntax against the expression inventory. Keep contextual inference, name resolution, evaluation order, failure spans and source-relative resource lookup intact. Record the reason for retaining any form in core.
- [x] Move `pattern`, `.parse` and `.scan` policies onto bounded text cursors in a separate batch. Preserve mismatch versus fatal error, Unicode offsets, whole-region commitment, progress checks, effect restrictions and diagnostics from input files.

The native compiler lowers the four queries, short-circuit booleans and collect/yield to ordinary scoped control flow and list storage. Query01–04 and Collect01–03 exercise the original syntax and lexical control targets. Graph01–03 cover the source adjacency builder. The source parse and scan policies use a bounded native recognizer. [RE-0008](proposals/0008-library-syntax.md) records why range storage, membership dispatch, capture typing and detailed mismatch tracking remain in core. The seven bundled pattern combinators use the same syntax mechanism available to project modules. [RE-0018](proposals/0018-pattern-terms.md) records the cursor boundary and the compatibility change for empty separators.

**Done when** each migrated form runs through its expansion on native and Wasm, with its dedicated evaluator branch removed. For each batch compare successful values, side effects, static rejection, first failure and source/data spans.

### 9. Deliver each accepted slice through the normal tools

- [x] Update the spec, examples and evolution status with each public change. Include migration examples for breaking spellings and behavior.
- [ ] Update browser and VS Code highlighting and completions. Check imported source-defined operations and syntax, debugger stepping and diagnostics. Rebuild the native compiler, browser compiler, stdlib bundle and VSIX from the same revision.
- [ ] Run [release verification](../ROADMAP.md), the IDE and playground checks, and the new cases across native execution, native-emitted Wasm, and the offline browser compiler. For migrations touching iteration or sorting, compare traversal count, allocation growth and key calls with the existing implementation.

**Done when** the same user program works from the CLI, browser and VS Code workflow using the released artifacts, with documented behavior and a recorded release version for each shipped proposal.

## Decisions to make first

| Decision | Recommended starting point | What depends on it |
|---|---|---|
| Who may define an operation for a type? | Its defining module; use an explicit wrapper for another interpretation. | Predictable structural resolution and project-defined methods. |
| What does a traversal promise? | Snapshot at traversal creation, ordered pulls, repeatable exhaustion; specify cursor effects explicitly. | `for`, `fold`, early termination, streaming zip and windows. |
| How are call labels written? | Required bare labels, `_` for positional arguments, separate external/local names. | Public signatures, migration and completion. |
| How much syntax can libraries claim initially? | Start with named brace blocks. Review legacy infix, postfix and unbraced forms individually. | Expansion scope, parser complexity and source compatibility. |
| What stays in Rust? | Bindings, checked types/effects/places, core control flow, scalar and storage operations, spans, and the host/VM boundary. | The primitive inventory and the criterion for removing an evaluator branch. |
