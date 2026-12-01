# Ravel Evolution

This directory records decisions about changes to Ravel that a program author or host can observe. Start here to propose syntax, a type-system rule, a standard-library operation, or a change to the native or WebAssembly host contract.

The [language specification](../SPEC.md) describes current behavior. A proposal explains a change, the reasoning behind it, and the release that shipped it. Routine fixes and documentation edits can go straight into a pull request.

## Proposal index

| ID | Title | Status | Release |
|---|---|---|---|
| RE-0001 | [Reusable text grammars in match patterns](proposals/0001-grammar-patterns.md) | Implemented | [v0.1.0](https://github.com/yabalaban/ravel-lang/releases/tag/v0.1.0) |
| RE-0002 | [Debugger commands for browser hosts](proposals/0002-browser-debugger.md) | Draft | Pending |
| RE-0003 | [Seeded left fold](proposals/0003-seeded-left-fold.md) | Accepted | On main, pending a tag |
| RE-0004 | [Counters and stable ranking](proposals/0004-counters-and-stable-ranking.md) | Accepted | Pending a tag |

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
