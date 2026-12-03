# RE-0010 · Declaration-site argument labels

| | |
|---|---|
| Status | Accepted |
| Revises | [RE-0004](0004-counters-and-stable-ranking.md) |
| First tagged release | Pending |
| Parameter syntax | Revised by [RE-0042](0042-simple-parameters.md) |

## Decision

```rl
fn take(_ xs, first n: Int) { xs.sort(first: n) }
part 1 = take([4, 1, 3], first: 2)
```

This returns `[1, 3]`. The declaration determines which names appear at the call site. A bare parameter requires its name as a label. A leading underscore makes a named binding positional. Two names give the external label and local binding respectively. A wildcard or destructuring pattern takes a positional argument. The receiver comes from the expression before the dot.

Direct calls preserve the declared order and evaluate each argument once, left to right. Repeated labels in a declaration and missing, unexpected or reordered labels at a call are errors. Short extension calls select an explicitly declared overload by its sequence of labels and positional slots. There are no implicit default expressions.

Function types describe positional inputs. Passing a declaration as a callback, assigning it to a variable or taking a bound method yields a positional function value. A bound overloaded method captures the full signature.

## Migration and verification

For an existing positional call `double(3)`, write `fn double(_ x) { x * 2 }`. To give callers a label, keep `fn double(x)` and use `double(x: 3)`. For sorting by a projection, change `xs.sort(f)` to `xs.sort(key: f)`. Calls such as `xs.fold(0, step)` and `xs.sort(first: 3)` keep their spelling.

[Labels01–07](../../scripts/conformance/projects.mjs) exercise both accepted and rejected programs. The ordering cases cover short extension calls and bound methods.

The [feature guide](../../site/features.md#function-arguments) shows all three declaration forms. The browser IDE and VS Code suggest the next valid argument label from visible signatures, including standard-library overloads.
