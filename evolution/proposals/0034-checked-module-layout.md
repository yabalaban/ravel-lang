# RE-0034 · Execute checked module layouts

| | |
|---|---|
| Status | Draft with implementation |
| First release | Pending |

Resolve canonical import paths during loading. The checker records which values, methods and type identities each import supplies and each module publishes, including selective re-exports and owned methods. The evaluator initializes the checked layout using live bindings. It no longer parses paths, enumerates constructor imports, or reclassifies exported statements. Checked images keep the resolved layout and source text for diagnostics.

Record privacy comes from the same checked declaration metadata used to enforce it during compilation. Pattern binder traversal and export unwrapping are shared between phases. Value storage, closures and constructor initialization still belong to evaluation. Source syntax imports stay in the parser bootstrap.

Validate diamond imports, re-exports, same-spelling type and constructor imports, aliases, visibility, and loaded image parity on native and Wasm hosts.
