# RE-0040 · Structured output, display and diagnostic text

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

## Motivation

A ticket should produce a number for a host and a readable label inside text. The old encoder knew the paths and storage layouts of individual library types. A project could not give an opaque type a representation.

```rl
type Ticket = opaque { number: Int }
extension fn encode(self: Ticket) { self.number }
extension fn display(self: Ticket) { "#\(self.number)" }
extension fn debug(self: Ticket) { "Ticket(\(self.number))" }

let item = Ticket { number: 7 }
part 1 = [item]
part 2 = "Admit \(item)"
part 3 = "\(debug: item)"
```

The answers are a list containing the integer 7, the text `Admit #7` and the text `Ticket(7)`.

## Proposed behavior

[Core output](../../std/core/output.rl) supplies three concepts and their defaults. The standalone result placeholder in `concept Encode { encode() -> _ }` lets each witness choose its result type. Calling `encode(item)` projects once. A part recursively projects its entire result into the host data vocabulary. Transparent data derives its representation from its components. An opaque record can expose selected data through its own encoder. Invalid nested results, imported private types and cyclic representations fail during checking.

Use `display(x)` or `\(x)` for human-readable text and `debug(x)` or `\(debug: x)` for explicit diagnostic text. Both produce Text. Interpolations accept expressions, including nested calls and strings. Evaluate and format them once in source order. Write `\\(` for a literal backslash and opening parenthesis. Static paths stay literal. Diagnostic fallback samples stored values. Automatic debugger inspection never calls any of these methods.

Only public, receiver-only, read-only methods of the declaring nominal type participate in automatic output. Type checking records the method slot using the nominal identity and validates the concrete receiver, including obligations inferred by generic implementations. Calling a formatter recursively on an equal value through interpolation raises a requirement error.

## Alternatives and trade-offs

A single string conversion would lose integer precision or structure for hosts. A separate Rust encoder per collection couples the engine to library storage and breaks when the same code moves to a project. A projection may allocate intermediate data, particularly for sets. Explicit diagnostic formatting can run user code, which makes it unsuitable for automatic debugger stops.

## Compatibility and verification

This revises [RE-0016](0016-callback-and-host-contracts.md), [RE-0023](0023-standard-library-boundary.md), [RE-0025](0025-structural-concepts.md) and [RE-0039](0039-standard-library-layers.md). Wasm entry points remain stable. Hosts must migrate dedicated Set, Grid and Range tags to List, List of Lists and an anonymous Record with start and end fields. See [the host examples](../../docs/embedding.md).

## Decision and delivery

Implemented on the development branch. [Engine tests](../../engine/tests/output.rs) cover relocated modules, nested projections, generic methods, effects, recursion and debugger isolation. [Output01–07](../../scripts/conformance/projects.mjs) exercise native and Wasm targets. Release pending.
