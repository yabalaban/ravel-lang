# Ravel for VS Code

Open a folder containing `.rl` files. The extension highlights Ravel source and shares its completion engine with the browser IDE. Press **Ctrl+Space** to request a suggestion.

| Type | Suggested completion |
|---|---|
| `local ` | Declaration keywords such as `fn`, `let` and `extension` |
| `import { Dis` with `} from "./distance.rl"` already present | The public type `Distance` from that module |
| A backslash inside double-quoted text | `\(value)` or `\(debug: value)` with the cursor at the expression |
| `"Walk \(deb` | The contextual label `debug: ` |
| `walk.dis` | `display()` with the cursor after the call |
| `readings.sel` | `select { … }` with the cursor inside the braces |
| `order { des` | `descending` from the library’s ordering clauses |
| `readings.sort(fi` | The named argument `first: ` |
| `import { bfs } from "std/graph/` | The published graph module paths, including `std/graph/bfs.rl` |
| `import { doubled } from "./` | Ravel modules relative to the current file |
| `#resource("` | Input paths relative to the current module |
| `syntax choose { value=te` | The imported `text_pattern` syntax fragment |
| `matc` | `match value { … }` with the cursor at the subject, or `match { … }` with the cursor inside the braces |
| `patt` | `pattern { … }` for a reusable text recognizer |
| `let counts: Ordered` | The core storage type `OrderedMap` |
| `type Rows<T> = al` | The contextual keyword `alias`, as in `type Rows<T> = alias Array<T>` |

The extension bundles the same standard-library source as the browser compiler. Browse a module and its imports in the [library reference](https://yabalaban.github.io/ravel-lang/library.html).

Type names come from the six core types and the exports of the bundled Ravel prelude. For example, `Text` and `Pattern<T>` are opaque records declared in Ravel source. Syntax fragments appear in clause captures, optional subject positions such as `syntax choose [expr]`, and fragment declarations. Locally declared and explicitly imported fragments work in those positions too.

## Working across files

In [the two-file Tour example](https://yabalaban.github.io/ravel-lang/tour.html#modules-and-output), open `main.rl` and request suggestions between the braces of `import { } from "./distance.rl"`. The editor offers the public names in that file. It leaves out `local let unit`. Selecting a name inserts just the identifier. Importing the type also brings its public methods into scope.

Use `local` for declarations that belong to one module. Use `export import` to publish selected names from a dependency. Completions follow re-exports and use unsaved text from open modules. Member suggestions come from visible declarations and can include methods for other receiver types. The compiler checks the actual receiver.

Inside a string, try `"Walk \(walk)"` and `"\(debug: walk)"`. Names and calls inside the parentheses use normal expression completion. Write `\\(` for literal text. The extension also recognizes `Encode`, `Display` and `Debug` from the prelude.

## Install and run

From the Ravel checkout, run `./scripts/rebuild-vscode.sh` to build the CLI and install the matching extension in your current VS Code profile. The script requires Rust with the `wasm32-unknown-unknown` target, Node.js with `npx`, and the `code` command. To install just the extension, choose **Extensions: Install from VSIX…** and select the [packaged extension](https://yabalaban.github.io/ravel-lang/ravel-language.vsix).

Run a program in VS Code’s integrated terminal. From the repository root:

```sh
target/release/ravel run examples/beacon-tape/main.rl
```

From another workspace, use the absolute path to that binary followed by `run main.rl`. Results appear as JSON in the terminal.
