# RE-0038 · Writable receivers and source-defined library behavior

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

[RE-0039](0039-standard-library-layers.md) extends writable methods to lexical receivers and moves the raw bindings into core.

## Motivation

The previous engine inferred storage mutation from the shape of a library method. A body such as `append(self, 12 div v)` could append the original argument and even suppress division by zero. A project implementing its own container also needed a separate assignment to install a replacement value.

## Proposed behavior

A receiver named after `var` denotes a writable place. Any module can use this in an extension on a type it owns. For example, this program returns 7 and 1.

```rl
type Score = { points: Int }
extension fn award(var self: Score, amount: Int, factor: Int = 2) {
    self.points += amount * factor
    self.points
}
var scores = [Score { points: 1 }]
let saved = scores
let award = scores[0].award
part 1 = award(3, 2)
part 2 = saved[0].points
```

The checker records the selected method and its write effect. Only the first extension parameter permits this modifier. All forms in a library overload family must agree on receiver mutability. A temporary or immutable root is a type error, including when saving a method. A writable method cannot implement a value-receiver requirement. Ordinary argument binding, definition-time defaults, pattern matching, early returns and failure propagation apply inside the body.

Evaluate the receiver and its index expressions before the arguments. A saved method retains its root, the evaluated keys and the module that selected its subscript operations. A native field or element projects the current storage. A computed subscript supplies a local value, refreshed on each saved call, with a single `updated` on successful exit. Returning early counts as success. A closure capturing that local after return retains the local value. It cannot repeat the setter. Save the method on the original subscript for subsequent writes through that subscript.

Project functions may declare `readonly fn` parameters under [RE-0016](0016-callback-and-host-contracts.md). A nested projection can use the declared proof. Callers must supply callbacks with provable effects. Fresh local changes are permitted. Resource reads and writes through captured places are rejected.

## Library behavior

- `indices()` moves from collections/access.rl to collections/traversal.rl and stays in the prelude. A project can implement `IndexedSequence<Item>` through `len`, integer `at` and `iter`. The author promises that indexing agrees with traversal. The checker verifies the shared item type. This excludes maps even for integer keys.
- Set insertion and removal use the private ordered map in Ravel. Range keys follow the ordinary structural rule for records of integers.
- `chars` is a prelude pattern over `rest`. Import `scalars` and `from_scalars` from `std/text/text.rl` for a storage-sharing round trip. Editing a copy invalidates the source location on that copy.
- `words_by(delimiters, rule)` from `std/syntax/pattern.rl` builds a pattern for tokens on a single line. Each delimiter scalar separates tokens. Empty tokens are skipped. Each nonempty token must match the rule in full. The line and section definitions share a checked boundary callback.
- A replacement library can rename the sole private field of Text or Pattern while preserving the checked shape. Set and Grid retain their ABI tags when the canonical type and backing shape match. The compiler still checks the driver signature, effect and field privacy.

## Alternatives and trade-offs

An exact forwarding optimization would have to preserve argument evaluation, observer events and diagnostics. Executing the source body directly keeps a single method semantics and adds call overhead. A custom getter can run arbitrary code, so a computed subscript needs explicit writeback. Native projections can keep a direct path without storing an extra copy of a collection.

## Compatibility and verification

The private checked image must be rebuilt. ABI v1 output remains unchanged. Replacement libraries need explicit `var` on writable receivers and the new bounded split binding. The former builtin `chars` needs a visible declaration in a replacement prelude.

[Conformance projects](../../scripts/conformance/projects.mjs) cover Receiver01–04, Sequence01–02, Contract02 and UserTerms01–03. [Generated tests](../../engine/tests/properties.rs) exercise snapshots, aliases, field renaming, type errors, origin invalidation, callback forwarding and checked-image round trips. The [engine notes](../../engine/INVARIANTS.md) describe the proof assumptions and timing checks.

## Decision and delivery

Implemented on the engine branch. Release decision pending.
