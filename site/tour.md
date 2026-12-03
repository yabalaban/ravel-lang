# Tour

These short programs explore patterns, syntax, grids, graphs and output across modules. Open any snippet in the playground to change it.

## Patterns

Describe a reading once. Use `parse` to read one pulse and `scan` to find pulses in a noisy tape. The answers are **3** and **10**.

{{program:tour-recognition}}

## Syntax

Give a new expression its own spelling. The clause captures three expressions and turns them into an inclusive bounds check. The result is **true**.

{{program:tour-syntax}}

## Grids

Read each line as characters and turn the rows into a rectangular grid. The exit is at **(2, 1)**. One step west is **'.'**.

{{program:tour-grid}}

## Graphs

Draw directed edges in source. Breadth-first search follows the graph’s neighbors and finds **2** hops from oak to ash.

{{program:tour-relays}}

## Modules and output

A walk has one length. A program can return it as an integer, show it with units, or describe it for debugging. Importing `Distance` brings its public methods along. The `local` binding keeps the unit label inside the module.

{{program:tour-output}}

Run the example to see **750**, **Walk 750 m** and **Distance(750)**. Change `"m"` to `"meters"` in `distance.rl`. Only the second answer changes.

[Explore the compiler and language features](features.html) · [Browse complete examples](examples.html)
