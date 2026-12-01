# RE-0008 · Library syntax and the expression core

| | |
|---|---|
| Status | Draft |
| Decision | Open |
| First release | Pending |

## Motivation

Ravel already lowers a trailing closure to a lambda argument. In contrast, a query such as `any x in xs where test(x)` has a dedicated parser, expression node, checker and evaluator. Library authors should be able to introduce forms that reuse the ordinary language semantics. [RE-0007](0007-structural-constraints.md) describes the corresponding requirements on values.

The first implementation, [RE-0012](0012-syntax-clauses.md), handles module-scoped delimited forms with identifier, expression and arm captures. The remaining expression inventory below tracks further lowering work.

## Native implementation update

The native compiler lowers all four unbraced queries into scoped variables, traversal and conditional expressions. An introduced traversal has its own exit target. A source `break`, `continue`, `return` or `yield` inside a captured expression keeps its lexical target. The same lowering represents `and` and `or` as conditional expressions. Generated statements do not add debugger stops. The original parser hook preserves the query spellings, precedence and first-class use of `sum`. Cases Query01–04 cover caller control flow, nested binders, empty identities, filtering and static rejection in skipped operands. Source-defined ordering is recorded in [RE-0015](0015-library-ordering.md).

A collect expression introduces a fresh list binding. Each yield appends to the nearest builder owned by its function through the same storage update used by list push. The evaluator no longer maintains an ambient stack of yield buffers. Collect01–03 exercise nested builders, early returns, closure captures and rejection across function boundaries.

Graph and digraph now use source-defined repeated clauses and a Ravel adjacency builder. The compiler has no graph literal node. Source-defined receiver forms implement `.parse` and `.scan`. The scan loop and result collection live in `std/patterns.rl`. A bounded host operation recognizes one candidate, advances by a Unicode scalar after mismatch, and preserves recursion, whole-region commitment and original diagnostic spans. Custom library bundles that need these spellings must supply the corresponding syntax exports. The tagged graph interface and the public source spellings are preserved.

### Retained core forms

List literals allocate one list and evaluate elements left to right. The empty map literal allocates ordered storage. Both retain contextual element inference and the value restriction. Tuple and record construction and named matches share the checked data and pattern representation. Trailing closures already lower to ordinary calls. Resource syntax stays attached to its source module so path validation and lazy host access preserve the resource origin.

Ranges are a pair of exact integer endpoints with a snapshot cursor and a public host encoding. Core membership evaluates its left operand before the collection, then selects the checked storage or receiver operation. Native map and set membership use keyed lookup. Range membership tests the endpoints directly. Eager scalar arithmetic, equality, type checking, place preparation, and checked storage updates remain primitive. Short-circuit booleans and postfix unwrap lower to core control flow and an ordinary method call respectively.

The text recognizer retains typed capture composition, bounded matching and text-boundary operations, ordered commitment, recursion/progress guards and furthest mismatch merging. The source scan policy owns retry, collection and termination. The bundled repetition, line, word and section policies use [library-defined pattern terms](0018-pattern-terms.md). A single recognition attempt can still produce a fatal error or a mismatch with source and input coordinates. These distinct outcomes are part of the host contract.

## Expansion

A proposed `syntax` definition recognizes tokens and produces scoped syntax trees before ordinary type and effect checking. A `pattern` expression builds a value that recognizes text when the program runs. The two can share grammar combinators. Source syntax additionally needs captures for expressions, binding patterns, arms, blocks and writable places. A captured arm keeps the binding relationship between its pattern and its body.

Start with delimited, lexically scoped forms. Keep the module/import parser, literal lexing, delimiter matching and operator precedence available to bootstrap the prelude. Recognizing an existing infix, postfix or undelimited query spelling needs an explicit parser hook. A named brace block alone cannot claim those spellings.

Introduced temporaries have fresh identities. Library helpers resolve at the definition and user expressions at the invocation. Keep user spans, module origin and debugger stepping locations through expansion. Expanded helpers receive the same primitive-access and effect checks as their written equivalents.

## Expression audit

| Current expression forms | Proposed owner and essential semantics |
|---|---|
| Literals, names, grouping, unit | Core lexing and binding. Grouping already disappears during parsing. Keep exact integers, Unicode scalars and unambiguous literal diagnostics. |
| Tuples, records, nominal constructors, field access | Core products, variants, construction and projection. Preserve nominal identity, field-before-method lookup and source-order field evaluation. Library syntax can construct these trees. |
| List literals and the empty map literal | Surface construction can lower to a typed fresh builder and ordered inserts. Keep allocation, value semantics, contextual element inference and the value restriction. An empty literal must retain its source typing even if a later lowering uses mutation. |
| Calls, labeled arguments, lambda, trailing closure, bound method | Core lexical closures and application. Resolve labels, extension selection and bound receivers statically where possible. Trailing closure syntax already lowers to a call. Preserve receiver evaluation once, argument order, lexical captures and writable bound mutators. |
| Unary minus, arithmetic, equality, comparison, membership, range | The parser can retain precedence and lower to resolved operations. Source definitions can implement derived comparisons, range construction and composite operations. Exact scalar arithmetic, floor division and basic comparison need primitive support. For `key in make_map()`, evaluate the key before the collection even if the target operation is a receiver method. |
| Boolean `not`, `and`, `or`; `if` | Keep conditional control flow. Lower short-circuit operators to branches. Check both operands statically and evaluate only the live branch. A one-arm `if` discards its body result. |
| Reads, defaulted reads, writes through a subscript | Resolve lookup and update operations through constraints. A miss on a map evaluates the default in its original control context; an invalid list index still fails. Core writable places handle nested copy-on-write updates, receiver/key evaluation once, and read/modify/write sequencing. |
| Postfix unwrap | Postfix syntax can lower to a match on the selected option constructors. Evaluate once, return the payload on success and report a requirement failure at the user's unwrap on an empty option. |
| Subject match and named match | Keep ordered dispatch, scoped bindings and failure propagation. A named match can lower to a unary closure over a match if it retains eligibility for use as a read-only pattern helper. Preserve the original no-match span. |
| `collect` and its `yield` statements | Lower to a scoped fresh list builder and append to the nearest collector. Nested collectors have distinct targets. Function boundaries isolate yield. Keep `return`, `break` and `continue` targeting their original constructs. |
| `count`, `sum`, `any`, `all` queries | Library expansion to a loop over a snapshot, with a fresh binding per iteration and a scoped result. Preserve domain evaluation once, failure on pattern mismatch, filter-before-term order, empty identities and early exit for `any` and `all`. |
| `graph`, `digraph` | Delimited syntax can lower to an adjacency builder. Evaluate endpoints once in source order. Preserve isolated vertices, direction, insertion order and duplicate-edge handling. Keep the public graph type and host behavior while changing representation. |
| `pattern`, `.parse`, `.scan` | Move recognition policy into combinators over a bounded text cursor. Keep source origin, scalar offsets and recursion/progress accounting available. Pattern construction needs scoped typed captures and effect checking. Distinguish mismatch from fatal failure, merge furthest expectations and preserve whole-region versus prefix selection. A plain optional return loses information. |
| `#resource` | Surface syntax can call a host intrinsic. Validate and resolve the literal path relative to the source module. Read from the host only when executed and preserve text origin for diagnostics. |

Value-pattern wildcards, literals, binders, tuples, records, variants and list-prefix/rest matching need a checked destructuring representation. An implementation can compile it to tests and projections. An applied text pattern or named match additionally calls the recognizer or helper subject to the read-only effect rules. These same facilities serve parameters, `let`, `expect`, `for case` and query bindings.

## First experiments and verification

1. Add a delimited `matching { … }` in library source as in [RE-0006](0006-partial-collection-transforms.md). Expand to an ordinary match returning an option. Check constructor patterns, captures, fallback and fatal errors. Verify that a caller binding named like an internal temporary cannot capture it.
2. Lower an existing query to a scoped loop. For `any x in xs where hit(x)`, start with false and stop on the first true result. Use a fresh internal exit target. A user-written `return` inside the predicate must still exit the user's function. Include cases with effects, empty input and deliberate errors after the winning item.
3. Run each retained spelling against its expansion on the native evaluator and Wasm. Compare values, effects, first diagnostic and source span. Enable a replacement only when these agree, including static rejection in dead branches.

This design leaves binding, types and constraints, effects, control flow, checked storage and host access in the implementation. It permits a library-defined surface form to use those facilities without adding a new evaluator case for each spelling.
