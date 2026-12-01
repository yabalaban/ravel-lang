# Tour

A radio receiver has recorded four readings. One arrived while the receiver was muted. Start with the numbers, recover them from a noisy tape, then work out which readings the listener actually heard. Each stop gives you a complete program to run and one change to try.

## Values and answers

Use `let` to name an immutable value. A list keeps its elements in order, including duplicates. Each `part` reports one answer. Here the first part adds the readings and the second counts how many fell below zero.

{{program:tour-readings}}

The answers are **98** and **1**. A negative reading still contributes to the sum.

> **Try it.** Change `90` to `9` and run again. The sum drops to **17**. The count stays at **1**.

## Recognize a reading

On tape, a reading looks like `pulse(03)`. Put the two pieces of punctuation in quotes and place the `int` pattern between them. The punctuation consumes text and the integer supplies the value. Every pattern clause ends with a semicolon.

{{program:tour-recognition}}

Part 1 gives **3**. The same pattern can scan a longer text for successive matches. It picks up `pulse(7)` and `pulse(03)`, skips the malformed `pulse(?)`, and gives **10** for part 2.

> **Try it.** Add an `x` inside the quoted example on the `part 1` line, making it `"pulse(03x)"`. The pattern expects a closing parenthesis after the digits. A whole-text parse stops the run there. Restore the original line, then replace `pulse(?)` in the tape with `pulse(5)` to get **15** for part 2.

## Match a reading with a text pattern

Now imagine the receiver gives you one candidate per frame. Define the decoding decision once with `match { … }`. The result is a function you can pass to `map`.

{{program:tour-dispatch}}

The first arm runs the `pulse` pattern against the whole frame and binds its integer to `n`. The wildcard gives every other frame a value of zero. The three frames become `[7, 0, 0]`, so the answer is **7**. The leading `xx` matters here.

> **Try it.** Remove the wildcard arm, including its semicolon. The program still compiles. The second frame now produces a match diagnostic when you run it.

## Remember when the radio is quiet

The real tape also contains `quiet()` and `listen()`. Give each recognized event a constructor. `Pulse` carries an integer, while the two switches carry no payload. The expression after `=>` in each pattern clause constructs the corresponding value.

{{program:beacon-tape}}

Open `tape.txt` in the playground. The four pulses carry `7, 90, 3, -2`. Part 1 uses `select { Pulse(n) => n }` to feed only pulse readings to `sum`, giving **98**. Part 2 walks the same events in order. The guard `where listening` adds a pulse only while the receiver is on. The wildcard skips the muted `90`, giving **8**. The browser supplies this input through `#resource`.

> **Try it.** Replace the first `quiet()` in the input with `listen()`. Both answers become **98**. The source and its pattern stay the same.

## Describe a traversal with a concept

`summary` needs two things from its input. It asks for a length and a traversal of integers. Name those requirements once with `concept`. An array of readings and a half-open integer range both satisfy them.

{{program:tour-concepts}}

The two answers are **(3, 15)** and **(3, 18)**. The import shows where the collection concepts live. The shipped prelude also makes them available automatically.

> **Try it.** Change `5..8` to `5..5`. The empty range gives **(0, 0)**.

## Follow a pulse through a network

The dish sends its next pulse at tick 7. Each relay takes one tick to forward it. Declare the links with `digraph`, then give `bfs` the starting vertex and the graph’s `neighbors` method. One search answers both destination queries.

{{program:tour-relays}}

`fn` defines a named function. The parameter `hops: Option<Int>` can hold `Some(n)` when the destination is reachable or `None` when it is isolated. The `if case` branch unwraps a reachable distance and adds it to the send time. The `else` branch returns `None`. Harbor is two hops away, so part 1 reports **Some(9)**. Island is isolated, so part 2 reports **None**.

> **Try it.** Replace the standalone `"island";` line with `"ridge" -> "island";`. Part 2 becomes **Some(9)**.

## Take a different puzzle

Try [Paper folds](index.html?example=paper-folds#playground) to use several patterns as match arms and merge overlapping points with a set. Try [Tidal causeway](index.html?example=tide-crossing#playground) to use a pair of integers as a graph state. For a program spread across two files, open the [assembly interpreter](index.html?example=assembly#playground) and look at how `main.rl` imports instruction types and their pattern. For your own puzzle, [How-to](guide.html) has recipes for loading input, reading a grid, and tracing shortest paths.
