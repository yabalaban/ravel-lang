# Ravel Evolution

This directory records decisions about changes to Ravel that a program author or host can observe. Start here to propose syntax, a type-system rule, a standard-library operation, or a change to the native or WebAssembly host contract.

The [language specification](../SPEC.md) describes current behavior. Every change to public syntax, semantics, standard-library APIs, or host contracts must include an evolution record and a matching index entry. Update the relevant proposal or add a new one for a new decision. Routine fixes that restore specified behavior and documentation edits can go straight into a pull request.

## Proposal index

The [implementation plan](implementation-plan.md) tracks dependencies and acceptance criteria for structural constraints, library syntax and the source standard library.

| ID | Title | Status | Release |
|---|---|---|---|
| RE-0001 | [Reusable text grammars in match patterns](proposals/0001-grammar-patterns.md) | Implemented | [v0.1.0](https://github.com/yabalaban/ravel-lang/releases/tag/v0.1.0) |
| RE-0002 | [Debugger commands for browser hosts](proposals/0002-browser-debugger.md) | Draft | Pending |
| RE-0003 | [Seeded left fold](proposals/0003-seeded-left-fold.md) | Accepted | On main, pending a tag |
| RE-0004 | [Counters and stable ranking](proposals/0004-counters-and-stable-ranking.md) | Accepted | Pending a tag |
| RE-0005 | [Introduce text recognizers with `pattern`](proposals/0005-pattern-keyword.md) | Accepted | Pending a tag |
| RE-0006 | [Partial transformations over collections](proposals/0006-partial-collection-transforms.md) | Accepted | Pending |
| RE-0007 | [Structural constraints for the source standard library](proposals/0007-structural-constraints.md) | Draft | Pending |
| RE-0008 | [Library syntax and the expression core](proposals/0008-library-syntax.md) (native query lowering) | Draft | Pending |
| RE-0009 | [Selective module re-exports](proposals/0009-module-reexports.md) | Accepted | Pending a tag |
| RE-0010 | [Declaration-site argument labels](proposals/0010-argument-labels.md) · [Call examples](../site/features.md#bindings-functions-and-effects) | Accepted | Pending a tag |
| RE-0011 | [Type-owned receiver methods](proposals/0011-type-owned-methods.md) | Accepted | Pending a tag |
| RE-0012 | [Delimited and receiver syntax clauses](proposals/0012-syntax-clauses.md) | Accepted | Pending a tag |
| RE-0013 | [Structural parameter constraints, associated items and traversal](proposals/0013-structural-parameters.md) | Accepted | Pending a tag |
| RE-0014 | [Structural subscripts and membership](proposals/0014-structural-subscripts.md) | Accepted | Pending a tag |
| RE-0015 | [Library-defined ordering](proposals/0015-library-ordering.md) | Accepted | Pending a tag |
| RE-0016 | [Callback and host representation contracts](proposals/0016-callback-and-host-contracts.md) | Accepted | Pending a tag |
| RE-0017 | [Type-owned ordering and unwrap](proposals/0017-ordering-and-unwrap.md) | Accepted | Pending a tag |
| RE-0018 | [Library-defined pattern terms](proposals/0018-pattern-terms.md) | Draft | Pending |
| RE-0019 | [Standard library modules and collection contracts](proposals/0019-stdlib-modules.md) | Draft | Pending |
| RE-0020 | [Adversarial review of the standard library](proposals/0020-stdlib-review.md) | Draft | Pending |
| RE-0021 | [Pattern-directed control flow and lazy selection](proposals/0021-pattern-selection.md) | Draft | Pending |
| RE-0022 | [Enumerating graph arcs](proposals/0022-graph-arcs.md) | Draft | Pending |
| RE-0023 | [Standard-library types and the Rust boundary](proposals/0023-standard-library-boundary.md) | Accepted | On main, pending a tag |
| RE-0024 | [Library-defined pattern and match, and nested standard modules](proposals/0024-namespaced-source-syntax.md) | Accepted | On main, pending a tag |
| RE-0025 | [Structural concepts and standard-library domains](proposals/0025-structural-concepts.md) | Accepted | On main, pending a tag |
| RE-0026 | [Standard library layout and traversal review](proposals/0026-standard-library-review.md) | Accepted | On main, pending a tag |
| RE-0028 | [Grid enumeration](proposals/0028-grid-enumeration.md) | Draft with implementation | Pending |
| RE-0029 | [Pair combinations over iterables](proposals/0029-pair-combinations.md) | Draft with implementation | Pending |
| RE-0030 | [Function calls and closure parameters](proposals/0030-function-calls-and-closures.md) | Accepted | Pending |
| RE-0031 | [Pattern bindings, forwarded clauses and empty argument expansions](proposals/0031-pattern-bindings-and-forwarding.md) | Draft with implementation | Pending |
| RE-0032 | [Resolve extension calls and structural witnesses together](proposals/0032-extension-call-resolution.md) | Draft with implementation | Pending |
| RE-0033 | [Check coverage for matches and bindings](proposals/0033-pattern-coverage.md) | Draft with implementation | Pending |
| RE-0034 | [Execute checked module layouts](proposals/0034-checked-module-layout.md) | Draft with implementation | Pending |
| RE-0035 | [Resolve brace ownership and row scope](proposals/0035-syntax-brace-and-row-scope.md) | Draft with implementation | Pending |
| RE-0036 | [Library query and traversal APIs](proposals/0036-library-query-and-traversal-apis.md) | Draft with implementation | Pending |
| RE-0037 | [Correct type preservation and source boundary handling](proposals/0037-compiler-invariant-corrections.md) | Draft with implementation | Pending |
| RE-0038 | [Writable receivers and source-defined library behavior](proposals/0038-writable-receivers.md) | Draft with implementation | Pending |
| RE-0039 | [Standard library layers and lexical extensions](proposals/0039-standard-library-layers.md) | Draft with implementation | Pending |
| RE-0040 | [Structured output, display and diagnostic text](proposals/0040-output-protocols.md) | Draft with implementation | Pending |
| RE-0041 | [Public module declarations by default](proposals/0041-default-module-visibility.md) | Draft with implementation | Pending |
| RE-0042 | [One name per parameter](proposals/0042-simple-parameters.md) | Draft with implementation | Pending |
| RE-0043 | [Printing display text](proposals/0043-print.md) | Draft with implementation | Pending |
| RE-0044 | [Finding an item’s traversal index](proposals/0044-index-of.md) | Draft with implementation | Pending |
| RE-0045 | [Lazy cycling](proposals/0045-lazy-cycling.md) | Draft with implementation | Pending |
| RE-0046 | [Unfolding a seed into a list](proposals/0046-unfold.md) | Draft with implementation | Pending |
| RE-0047 | [The mod operator](proposals/0047-mod-operator.md) | Draft with implementation | Pending |
| RE-0048 | [Optional function returns](proposals/0048-optional-returns.md) | Draft with implementation | Pending |
| RE-0049 | [Forward pipe](proposals/0049-forward-pipe.md) | Draft with implementation | Pending |
| RE-0050 | [Lazy Cartesian powers](proposals/0050-cartesian-powers.md) | Draft with implementation | Pending |
| RE-0051 | [Appending and dropping the last list item](proposals/0051-list-end-operations.md) | Draft with implementation | Pending |
| RE-0052 | [Zero or empty fallback](proposals/0052-zero-or-empty-fallback.md) | Draft with implementation | Pending |
| RE-0053 | [Conditional value selection](proposals/0053-choose.md) | Draft with implementation | Pending |
| RE-0054 | [Repeating a state transition](proposals/0054-repeat.md) | Draft with implementation | Pending |

RE-0001 is a retrospective record of a decision that predates this process. Future proposals enter the index as drafts.

## Propose a change

1. Start with a small Ravel program. Show what the author wants to express, how the current compiler handles it, and what outcome you propose. An [issue](https://github.com/yabalaban/ravel-lang/issues) is a useful place to explore an early idea.
2. Copy [the template](TEMPLATE.md) to `evolution/proposals/NNNN-short-title.md`, take the next unused four-digit number in the index, and open a pull request with the document and its index row. If two drafts choose the same number, renumber one before merge. Keep a merged proposal’s ID stable.
3. Discuss concrete alternatives in the pull request. Record any change to existing programs, resource handling, diagnostics, or native and Wasm behavior. A small change can have a short proposal.
4. Link the maintainer’s decision and update the status in the document and index. When the change ships, add its implementation, conformance coverage, and first released version.

| Status | Meaning |
|---|---|
| Draft | The author is exploring the design. |
| In review | The proposal is ready for a decision. |
| Accepted | A maintainer has recorded the decision to adopt it. |
| Implemented | The feature has shipped in the linked release. |
| Declined | The decision and rationale remain available for future readers. |
| Withdrawn | The author has closed the proposal. |

An accepted proposal can still have an open implementation or an undecided release date. If a later proposal revises a shipped decision, link the two records so readers can follow the history.
