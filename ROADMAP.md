# Implementing v0.1.0

The first Rust milestone compiles exact integer programs both natively and inside WebAssembly. The browser demo compiles locally and instantiates the resulting program.

1. Source bundle, module resolver, UTF-8 spans, lexer and syntax tree. Reject import cycles and missing resources at the specified phase.
2. Static checking, generic immutable functions, nominal constructors, extension resolution and read-only pattern checks.
3. Evaluate the sequential core, exact integers, nested value semantics and fail-fast diagnostics. Supply primitive-backed standard library modules as source.
4. Implement text grammars and the input host. Run depths and assembly fixtures end to end; compare parts and error locations on native and Wasm.
5. Add grids, direction values and source-level graph search. Validate tied routes with the maze fixture.
6. Ship the browser-hosted compiler and emit standalone executable Wasm. Run the ABI probes on emitted modules and compare the semantic suite with the native runner before releasing either target. The embeddable IDE and puzzle workspace live in separate repositories.
