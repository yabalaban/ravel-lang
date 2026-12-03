# Engine invariants and measurements

Evidence for the engine changes since `191a6f7`. All programs here use the normal checker. The claims assume finite source bundles, well-formed UTF-8 and checked program images. Recursive algorithms also assume sufficient host stack and memory.

## Three counterexamples reproduced on the baseline

**Lexical lookup must distinguish a missing name from an uninitialized binding.** The following program checked as `Bool` and produced the integer `1`.

```ravel
let p = pattern { int; "1" => false; }
let result: Bool = "1".parse { p }
let int = pattern { "1" => true; }
part 1 = result
```

The evaluator treated an empty cell as permission to use the primitive `int`. Only a missing name can choose a primitive now. Reading an empty cell raises a requirement error, which stops recognition even when a later rule would match. The property checks both declaration orders for all five primitive terms.

**Binding a mutator reads the receiver.** This returned `[1,2,3,4]` even though the receiver was uninitialized when the method was selected.

```ravel
fn early() { a.push }
let f = early()
var a = [1,2,3]
f(4)
part 1 = a
```

Reading a mutable place now checks the same cell state as a lexical read. The property covers immediate calls, delayed calls, nested writes and compound assignment. Plain replacement of a root still needs no old value.

**A first write to packed storage must materialize values before dropping the bytes.** In a replacement library, add `export fn scalars(_ t:Text) { t.scalars }` to the module declaring Text. Then push onto a mutable copy of `scalars("β")` before reading any elements. The old `self.deref()` could select the implementation for the mutable reference, leaving the value vector absent. The first write panicked. Explicitly invoking `ArrayStorage`'s implementation initializes the vector. The write then discards the edited copy's packed state. A snapshot retains its own storage. The property exercises a Ravel recognizer built from `rest` and this projection.

## Machine-checked models

Run `z3 engine/proofs/invariants.smt2` from the repository root. All five counterexample queries returned `unsat`. The formulas check mathematical models. There is no automated refinement proof linking them to Rust, the standard library or the generated Wasm.

| Query | Proved in the model | Connection to the implementation |
| --- | --- | --- |
| Generalization | Removing environment variables commutes with each pending-constraint expansion and preserves its trigger. | In `check/inference.rs`, let S be the old frontier, E the fixed environment and F one constraint's free variables. The new frontier starts at S ∖ E. Both versions fire when F intersects S ∖ E. The new version adds F ∖ E. Induction over visits preserves the relation. Each changing pass adds at least one member of a finite universe. With no initial variables there is no trigger. The early return also requires no pending empty-collection check. |
| Checkpoint arithmetic | Every appended checkpoint is at or before the requested scalar. Block and residual reconstruct the index, with residual below 64. | In `eval/array.rs`, let B(i) be the byte length of the first i scalars. B(0) is zero. Assuming Rust's UTF-8 iterator semantics, advancing 64 from B(64k) yields B(64(k+1)) or fails before appending. A final residual scan reaches B(i). Slicing accepts EOF. Indexing also requires a next scalar. |
| Byte offsets | Subtracting the remaining suffix length yields the absolute byte position. Adding the origin stays inside the original source. | Requires an in-bounds input region and successful scalar advancement. Slice origins move by bytes. User-facing coordinates count scalars. |
| Mismatch merging | The furthest-failure operation is associative, commutative and idempotent. | Equal starts retain the greatest end and union the expected tokens. The model considers membership of an arbitrary token, so equality holds for the entire set. Fatal signals bypass merging. |
| Integer division | For every nonzero divisor, floor quotient and signed remainder reconstruct the dividend. The remainder is zero or has the divisor's sign and smaller magnitude. | The model reduces negative divisors to positive ones. The engine uses arbitrary-precision floor division. The Rust property independently checks 190 signed pairs. |

## Other evidence and outstanding obligations

The 24 generated properties in `tests/properties.rs` use independent expected values, exhaustive finite domains, declaration-order changes and equivalent source forms.

| Area | Evidence | Limits |
| --- | --- | --- |
| Module identity | Canonicalization removes empty and dot components, pops parent components and rechecks the resulting prefix. A second pass on an accepted result therefore preserves every component. Checked 6,561 four-component inputs. The import test checks all 512 directed graphs on three modules against transitive closure, including order and loader counts. | The graph oracle covers three modules plus a trivial prelude. |
| Patterns | All 511 nonempty subsets of nine Boolean pair patterns are checked against a four-input truth table in fixed arm order. Other generators cover active pattern cells, constructor arity, alternatives, list tails and wildcard discards. A wildcard cannot bind names or fail, so no discarded suffix needs allocating. | Recursive data types, guards and arbitrary active patterns are outside the finite truth table. |
| Inference and scope | On an acyclic substitution graph, following a bound variable or visiting each constructor child yields the same free leaves as normalization by structural induction. The occurs check compares equal roots before searching descendants. Tests vary branch order, mutable storage, shadowing, aliases, private fields and witness callbacks. | General solver termination, principal types and complete higher-order effect soundness remain open. |
| Calls and syntax | Source arguments are evaluated in order before a checked plan selects values or stored defaults. Permutations check the effect trace, including ignored fields and repeated calls. Other tests vary arity, grouped expressions, nested captures, compact generic initializers and image round trips. | No general proof that every generated site has a unique key or that every checker plan is valid. |
| Runtime | Packed reads, iteration, writes and text coordinates are checked against Unicode scalar vectors. Ordered map and set updates use a separate sequence oracle. The native observer memoizes only immutable spans within one run. Tests count callback events as well as checking coordinates. | Arbitrary closure graphs, resource exhaustion and native/Wasm equivalence on all programs remain open. |

The corpus runner exercises all 319 current conformance projects. It compares the original oracle with two variants using canonical path aliases, Unicode LF or CRLF prefixes, and checked-image serialization for valid programs. It checks values and adjusted diagnostic locations, phases, codes and input data. Error prose may include generated byte positions and is excluded. This gives 812 transformed observations. Through `191a6f7`, nine reachable commits touch the engine, several bundling many changes. There is no complete one-to-one inventory of historical bugs. Corpus transformations and the targeted laws do not establish that every historical bug has a dedicated semantic property.

## Reproduction and results

```sh
cargo test --workspace
cargo run --release -p ravel-engine --example corpus
cargo run --release -p ravel-engine --example measure
z3 engine/proofs/invariants.smt2
```

The corpus runner uses Node to load the repository's fixture definitions. The timing harness runs without Node. To compare revisions, copy the same `engine/examples/measure.rs` into the baseline checkout and run the command in each checkout using separate target directories. Results below are native Linux x86-64 release medians in milliseconds, one warmup and five measured runs per case. Runtime timings include fresh evaluator setup, resource loading and output encoding, with compilation measured separately. Each runtime checks its answer.

| Workload | Baseline | Changed | Baseline / changed |
| --- | ---: | ---: | ---: |
| Compile a range sum | 10.051 | 8.528 | 1.18× |
| Compile 2,000 closed bindings | 442.411 | 13.253 | 33.4× |
| Sum a 10,000-element range | 16.010 | 16.600 | 0.96× |
| Parse and sum 2,000 lines | 12.523 | 11.148 | 1.12× |
| Index Unicode text 2,000 times | 1,544.897 | 6.635 | 233× |
| Slice one scalar 2,000 times | 1,144.239 | 11.697 | 97.8× |
| Read scalar length 2,000 times | 274.346 | 6.381 | 43.0× |
| Parse a million scalars and read length | 39.104 | 2.392 | 16.3× |
| Match a list prefix 2,000 times | 731.307 | 2.461 | 297× |
| Observe a loop after 10,000 source lines | 662.073 | 4.097 | 162× |

The large gains occur where the baseline repeatedly scanned a prefix or copied a discarded suffix. For q valid scalar lookups up to index m, the sparse index does O(m + 64q) scalar work and stores at most floor(m/64) offsets. A first length query separately counts the scalars. Span memoization uses one entry per distinct observed location in a run. The range sum was 3.7% slower in this run. Small differences on a shared machine warrant repeated measurements. There is no whole-engine speedup factor.

## Rust boundary

The engine source went from 11,375 to 11,361 lines under `engine/src`. The new tests, harnesses, models and notes increase the overall tree size. The main simplifications consolidate primitive registration, witness effects, pattern mismatch handling, delimiter masking and ordered deletion. Half the engine would be roughly 5,700 lines. Removing the duplicate logic found here falls far short of that.

The strongest migration candidate is `chars`. The test library implements `pattern { t=rest => scalars(t); }` in Ravel. Before shipping, reconcile the provenance of reconstructed text and the semantics of shadowing primitive terms. The bundled library is unchanged. Set operations could reuse map operations in Ravel once receiver writeback supports single evaluation of nested places and saved mutators. Line and word rules could move above a scalar-aware bounded cursor interface. Keep cursor validation, UTF-8 storage, copy-on-write, checked call evidence and host encoding in the engine until replacements preserve those contracts.
