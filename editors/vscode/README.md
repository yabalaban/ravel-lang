# Ravel for VS Code

Open a folder containing `.rl` files. The extension highlights Ravel source and shares its completion engine with the browser IDE. Press **Ctrl+Space** to request a suggestion.

| Type | Suggested completion |
|---|---|
| `readings.sel` | `select { … }` with the cursor inside the braces |
| `order { des` | `descending` from the library’s ordering clauses |
| `readings.sort(fi` | The named argument `first: ` |
| `#resource("` | Input paths relative to the current module |

## Install and run

From the Ravel checkout, run `./scripts/rebuild-vscode.sh` to build the CLI and install the matching extension in your current VS Code profile. The script requires Rust with the `wasm32-unknown-unknown` target, Node.js with `npx`, and the `code` command. To install just the extension, choose **Extensions: Install from VSIX…** and select the [packaged extension](https://yabalaban.github.io/ravel-lang/ravel-language.vsix).

Run a program in VS Code’s integrated terminal. From the repository root:

```sh
target/release/ravel run examples/beacon-tape/main.rl
```

From another workspace, use the absolute path to that binary followed by `run main.rl`. Results appear as JSON in the terminal.
