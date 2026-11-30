# RE-0002 · Debugger commands for browser hosts

| | |
|---|---|
| Status | Draft |
| Implementation | [Browser compiler adapter](../../web/compiler.mjs) and [IDE](../../ide/) |
| First tagged release | Pending |

## Motivation

A puzzle author sets a breakpoint on an update inside a loop. They need to see the binding before that update, then resume and see it change on the next visit to the same source line. A browser host also needs to tell repeated visits apart when execution enters an imported module.

```rl
var total = 0
for n in [2, 3] {
    total += n
}
part 1 = total
```

## Proposed host contract

The browser adapter takes the same entry, source, library, and resource maps used for a run. A command carries a mode, the index of the previous stop, and optional breakpoints identified by project path and one-based line number. Step stops before the next project statement. Continue stops on a matching line, a work limit, completion, or a diagnostic. A pause includes a source span and previews of visible bindings. In the example above, the two stops on line 3 show `total` as 0 and 2. Completion returns 5.

The [embedding documentation](../../docs/embedding.md#debug-in-a-browser-worker) describes the adapter supplied with the hosted IDE. This proposal records the interface for consideration as a supported release API.

## Implementation and trade-offs

The first implementation rebuilds and replays a fixed project and its input to reach a stop. Deterministic execution makes the result reproducible on a static site. Inspection captures values only at the selected stop. Reaching late statements repeatedly costs more work.

A suspended interpreter would allow cheaper repeated steps and would require a resumable execution stack or host-level suspension. The pause index lets a future implementation keep execution state across commands. Source edits start a new session.

## Compatibility and verification

The native observer, CLI output, and standalone executable interface retain their existing contracts. [Engine tests](../../engine/tests/host.rs) cover lexical bindings, repeated loop visits and diagnostics. The [adapter tests](../../scripts/check-bootstrap.mjs) exercise the exported compiler Wasm. [IDE tests](../../scripts/check-ide.py) exercise breakpoints in an imported module from a browser.
