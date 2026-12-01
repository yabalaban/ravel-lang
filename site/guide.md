# How-to

Pick the task you’re working on. Each recipe gives you a piece of a puzzle solution or a command you can use on your own files. For a first look at the language, follow the [Tour](tour.html).

## Load your puzzle input

Open [Depth readings in the playground](index.html?example=depths#playground). Select `depths.txt` and click **Load input…** to replace the sample with a local UTF-8 file. You can also type directly into the input tab. The program still refers to that input by its project name.

```rl
let depths = #resource("depths.txt").parse { lines { int } }
```

With the sample readings `3, 1, 4, 2, 7` on separate lines, **Run** gives **2** rises between adjacent readings and **1** rise between three-reading windows. Replace the input with one reading per line for `5, 4, 3` and both answers become **0**. Press **Ctrl+Enter** or **⌘+Enter** to run from the editor. **Stop** ends the current run.

## Debug a solution

Open the [IDE](ide.html) and press **Debug**. It pauses before the first executable statement in a project file. **Step** advances to the next executed statement, including one inside a called function. Click a line number to add a breakpoint, then press **Continue**. The editor opens the file where execution stops, and **Locals** shows values in scope at that point. **Stop** ends the session and unlocks editing.

Use **New file** for another module or input file. Select an input tab and use **Load input…** to replace its text. This browser saves files and breakpoints locally. **Ctrl+Enter** or **⌘+Enter** runs the current project.

## Complete a name or file path

In the [IDE](ide.html), type `readings.wi` in the starter program. Choose `windows(k)` with **Tab** or **Enter**, then type the window size between the parentheses. Inside `#resource("`, suggestions come from input files in your project. **Ctrl+Space** or the **Suggest** button opens suggestions on demand. Use the arrow keys to choose an item and **Escape** to dismiss the list.

For a Ravel-specific example, define `let point = pattern { x=int "," y=int; }` and `let p = "3,5".parse { point }`. Typing `p.` offers the captured fields `x` and `y`. Inside `readings.sort(fi`, accepting `first:` inserts the label and a space. Inside `order { des`, completion offers `descending`. Signatures and ordering clauses come from the standard-library source. The compiler checks the receiver and arguments when you run.

When writing an import, type `import { bfs } from "std/graph/` and select `std/graph/bfs.rl`. Accepting the suggestion completes the quoted path. Type `./` to see modules alongside the current source file. Both the IDE and VS Code read standard paths from their bundled library. [Browse the module index](library.html).

## Resize the workspace

Drag the divider between two panes to give the puzzle, editor, output or locals more room. You can also focus a divider with **Tab** and adjust it with the arrow keys. Double-click a divider to restore its original position. The IDE and AoC remember their own sizes across visits.

Use a pane’s **Focus** button for a full-width view and **Escape** to return to the split. **Reset sizes** restores the default sizes and keeps your files and breakpoints. On phones, scroll down the IDE to see the editor, output and locals in one column.

## Solve an Advent of Code day

Open the [AoC workspace](aoc.html). The official puzzle appears on the left and the IDE on the right. On phones, the panes stack from top to bottom. Scroll from **Puzzle** to **Editor**, **Output** and **Locals**, or use **Jump to editor** from the puzzle header. Your saved split sizes return when the screen widens. The first visit opens 2021 day 1 alongside the Depth readings program and a small sample input. Open **depths.txt** and load your own readings to solve it.

Choose a year and day and click **Load puzzle**. Each day has its own saved files and breakpoints. Other days start with `main.rl` and an empty `input.txt`. Use **Open on AoC** to sign in, get your personal input, or submit an answer on the official site.

## Run locally

The examples here target the current development compiler and its bundled standard library. From a Ravel checkout with Rust, Node.js, and the VS Code `code` command available, run the following in the integrated terminal.

```sh
rustup target add wasm32-unknown-unknown
./scripts/rebuild-vscode.sh
target/release/ravel run examples/signal-ranking/main.rl
```

The script rebuilds the native CLI under `target/release/` and installs the matching VS Code extension in your current profile. Open a folder containing `.rl` files for editing and resource-path completion. From that folder, run `/path/to/ravel-lang/target/release/ravel run main.rl` with your checkout’s actual path. The CLI prints ordered JSON parts with exact integers encoded as decimal strings.

For an editor-only installation, download the [VS Code extension](ravel-language.vsix) and choose **Extensions: Install from VSIX…**. For an earlier tagged toolchain, use the corresponding [release archive and notes](https://github.com/yabalaban/ravel-lang/releases).

## Read a grid

Read each line as characters and call `.grid()` on the rows. This map marks its start with `S` and its exit with `E`.

```text
S...
.##E
```

{{program:howto-grid}}

The positions are **(0, 0)** and **(3, 1)**. Coordinates are `(x, y)`, measured from the top left. All rows must have the same width, and `only_position` requires exactly one matching cell. Move the exit one place left in `map.txt` and part 2 becomes **(2, 1)**.

## Parse a line into a record

Name each capture you want to use. Here `segment` uses the same coordinate pattern twice and exposes both points as fields.

```rl
let point = pattern { x=int "," y=int; }
let segment = pattern { start=point " -> " end=point; }
let path = "01,2 -> -3,4".parse { segment }
part 1 = path.end.x - path.start.x
```

The result is **-4**. For a different file layout, see the input shapes in [Features · Text patterns](features.html#text-patterns).

## Handle mixed input lines

A page of folding instructions can contain both dots and creases. Give each format a pattern, then use the patterns as match arms. This small version returns a number for each kind of line.

```rl
let point = pattern { x=int "," y=int; }
let crease = pattern { "fold x=" int; }
let read = match {
    point(p) => p.x + p.y;
    crease(k) => k;
}

part 1 = read("01,2")
part 2 = read("fold x=7")
```

The answers are **3** and **7**. An unexpected line fails at the match. Add a wildcard arm when the puzzle specifies how to handle other lines. [Open Paper folds in the playground](index.html?example=paper-folds#playground) for the version that performs the folds.

## Count repeated values

Start a mutable map and increment the count for each stop. A new key starts at zero.

{{program:howto-counts}}

The answers are **2** and **0**. Reading `"west"` with a default leaves the map unchanged. The update inside the loop inserts a missing key. Append another `"north"` to the list and the first answer becomes **3**.

## Rank signal IDs

Count the IDs, take the two most frequent, and sum the ID from each `(id, frequency)` pair.

{{program:signal-ranking}}

In the sample, 8 appears three times. IDs 3, 5 and 10 appear twice; 3 wins the second spot because it appeared first. Part 1 is **11**. The two smallest readings are both 3, so part 2 is **6**. `counts[99]` gives zero, and `counts.items()` still lists only the four observed IDs.

Use `counts.least_common(2)` for the rarest IDs. To reuse an ordering elsewhere, give it a name and pass it to `rank`. Equal keys retain their input order.

```rl
let by_frequency = order { descending match { (_, frequency) => frequency; } }
let leaders = counts.items().rank(by_frequency, first: 2)
```

## Count events along a path

In [Dial rotations](index.html?example=dial-rotations#playground), the pattern reads each instruction as a direction (−1 or 1) and a distance. The example uses `fold` to keep only the current position and two totals. To inspect each turn, keep its landing position and its zero-click count with `collect`. Replace the example from `fn advance` onward with these lines.

```rl
let visits = collect {
    var pos = 50
    for (dir, n) in turns {
        let travel = (dir * pos) % 100 + n
        pos = (pos + dir * n) % 100
        yield { pos: pos, clicks: travel div 100 }
    }
}

part 1 = count {pos} in visits where pos == 0
part 2 = sum clicks for {clicks} in visits
```

The dial has 100 positions. From 2, three left clicks run through 1, 0 and 99. Measured in the direction of travel, that turn starts at 98 and finishes at 101. Dividing 101 by 100 counts one visit to zero. For the four turns in the playground, three turns end at zero and five clicks reach it.

## Split a program into files

Put a reusable pattern in `geometry.rl` and export its name.

```rl
export let point = pattern { x=int "," y=int; }
```

Import it from `main.rl`. With the same point on two lines of `points.txt`, part 1 reports **1** distinct point.

```rl
import { point } from "./geometry.rl"

let points = #resource("points.txt").parse { lines { point } }
part 1 = points.to_set().len()
```

Imports and resources resolve relative to the file that declares them. The CLI uses the entry file’s directory as the project root by default. Pass `--root DIR` for a larger project containing the entry. [Open Assembly interpreter in the playground](index.html?example=assembly#playground) to see a two-module puzzle.

## Find every tile on a shortest path

If every move costs one, `bfs` gives the fewest moves to each reachable goal. [Fewest transfers](examples.html#transfers) uses this to plan train journeys.

In [Shortest paths](examples.html#maze), stepping costs 1 and turning costs 1000. A tile can have different remaining costs depending on the direction you face, so search over `(position, facing)`. These are the last three lines of the solution.

```rl
let routes = dijkstra((start, East), moves, goal: at_exit)
part 1 = routes.cost
part 2 = routes.states_on_any_best_path().count_distinct_by { (pos, _) => pos }
```

Part 1 returns the cheapest cost, **3006**. For part 2, two equally cheap routes can visit different tiles. Taking every state on a cheapest route and counting distinct positions gives **13**. [Open Shortest paths in the playground](index.html?example=maze#playground) to edit the maze or its turn cost.

## Run emitted Wasm in JavaScript

Build an executable from `main.rl` with `./ravel build main.rl -o puzzle.wasm` (in Windows PowerShell, use `.\ravel.exe`). The module contains the program and runtime. A JavaScript host passes input text on each run. [Embedding Ravel](embedding.html#run-a-compiled-program) shows how to load the module, supply a resource, and read the answers.
