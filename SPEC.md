# Ravel language specification

This specification tracks the compiler and standard library on `main`. Sections 1–10 define the language and host boundary. Section 11 describes conformance tests. For the first tagged release, see the [v0.1.0 specification](https://github.com/yabalaban/ravel-lang/blob/v0.1.0/SPEC.md).

On the current development branch, `pattern { … }` introduces the reusable text recognizer spelled `grammar { … }` in v0.1.0. Its current type is `Pattern<T>`. The bundled prelude supplies both `pattern` and `match` as source-defined syntax. See [RE-0024](evolution/proposals/0024-namespaced-source-syntax.md).

## 1. Compilation unit

| Input | Rule |
|---|---|
| Entry | One case-sensitive path to an `.rl` module. Only this module may declare parts. |
| Sources | A finite map of paths to UTF-8 modules. Imports select exported declarations by name. Importing a variant type also imports its constructors. |
| Standard library | Supply the versioned `std/` tree as **Ravel source** to the compiler on both targets. Implicitly import the exports of `std/prelude.rl` into each project module. The prelude and its dependencies use explicit imports. An `export import` also publishes the selected bindings, including their constructors and extension call forms, with their original module identities. |
| Resources | A separate map of paths to UTF-8 text, supplied at **run time**. Changing an input file does not require recompilation. |
| Targets | A native runner and a browser-hosted compiler that emits executable WebAssembly (§10). |
| Capabilities | Sequential evaluation with bundled input. No network, threads, async operations, dynamic loading, or ambient file access. |

Module declarations are public by default. Prefix a declaration with `local` to keep its names in that module. This covers `let` patterns, `var`, functions, extensions, types and their constructors, concepts, syntax and syntax fragments. Explicit `export` on a declaration is redundant. An ordinary import stays private. Use `export import` to forward selected names. Importing a variable gives a live, read-only view of the owner's binding. Only the owner can write it. Visibility modifiers cannot be combined or applied to a block binding, statement, part or arbitrary expression. Block bindings stay lexical.

1. Resolve import and resource paths relative to the declaring file. An import starting with `std/` resolves from the library root. Use slash separators; collapse `.` and `..`. Reject absolute paths, drive-prefixed canonical paths, backslashes, empty names, root escapes, project definitions under `std/`, and duplicate canonical paths.
2. Load the dependency graph reachable from the entry and prelude. An import cycle, missing source, invalid UTF-8 source, unknown export, or duplicate imported name is a static error. A missing resource is a runtime error only if its directive executes.
3. Type-check before executing any module. Initialize the prelude first, then imports depth-first in written order, once per canonical module. Within each module evaluate value initializers and statements in source order. Types and function signatures are in scope throughout the module. A local function can be referenced before its declaration through its shared signature, and its body is checked with the bindings visible at the declaration. An initializer reading a still-uninitialized module binding fails.
4. Each `part N = expr` has a unique positive label. Evaluate it at its declaration. On success return the parts in declaration order. On failure return one diagnostic and discard all part results. A module without parts is valid.

## 2. Lexical rules

| Token | Definition |
|---|---|
| Identifier | ASCII letter or underscore, followed by ASCII letters, digits or underscores. Names are case-sensitive. A lone `_` is reserved. |
| Integer | Decimal digits, optionally separated by single underscores between digits. Leading zeros are decimal. The sign is a separate source token. |
| Text / Char | Double-quoted text / single-quoted Unicode scalar. Escapes: `\\`, escaped delimiter, `\n`, `\r`, `\t`, `\u{H…}` (1–6 hex digits identifying a scalar). Raw line endings and invalid escapes are errors. |
| Layout | Space, tab, LF and CRLF. A `//` comment ends before the next line ending or EOF. Longest token wins. A file may start with a UTF-8 BOM; ignore it in source. Resource text preserves it. |
| Namespaces | Uppercase initial for nominal types and constructors. Lowercase or underscore initial for declared values. Type and value names resolve separately. |

Reserved words: `import from export local type concept let var fn extension part return if else while for case in break continue yield collect syntax expect true false and or not div mod where`. Quantifier names, grammar combinators, graph forms, and `default` are contextual in the productions below. Thus `sum` in `.map(sum)` is an ordinary value.

Double-quoted text expressions allow `\(expr)` for display and `\(debug: expr)` for explicit diagnostic formatting. Evaluate each expression exactly once, from left to right, and format it before continuing. Delimiters balance inside the expression, which may itself contain strings or closures. Write `\\(` for a literal backslash followed by a parenthesis. Character literals, import paths, `#resource` paths and literal pattern tokens cannot interpolate.

Separate statements with a newline or semicolon; the closing brace or EOF ends the last statement. Ignore newlines within parentheses or brackets, after an unfinished operator or arrow, before a chained dot, and within grammar sequences. Blank lines separate nothing. Each grammar or match clause has its **own mandatory final semicolon**, including the last clause. A newline cannot terminate a clause. A semicolon between ordinary statements discards the preceding value; a semicolon terminating an arm belongs to the arm.

## 3. Concrete syntax

EBNF uses `[x]` for optional text, `{x}` for repetition, and quoted terminals. `csv(X)` is one or more comma-separated X with an optional trailing comma. `name`, `integer`, `string`, and `character` denote §2 tokens. `valueName` denotes a local binding identifier. Statement separators follow §2 and are elided below. Infix precedence is specified after the productions.

```ebnf
module      = { importDecl }, { top } ;
importDecl  = ["export"] "import" "{" csv(importName) "}" "from" string ;
top         = ["local" | "export"] (conceptDecl | syntaxDecl | typeDecl | fnDecl | extDecl | letDecl | varDecl)
            | "part" integer "=" expr | stmt ;
typeDecl    = "type" name ["<" csv(name) ">"] "="
              ( "alias" ty | "opaque" ["{" csv(fieldType) "}"] | "{" csv(fieldType) "}" | ctor { "|" ctor } ) ;
conceptDecl = "concept" name ["<" csv(name) ">"] "{" requirement {requirement} "}" ;
requirement = name "(" [csv([name ":"] ty)] ")" "->" ty | ty | "type" ty
            | "self" ("<" | "==") "self" ;
syntaxDecl  = "syntax" valueName [("(" valueName ")") | ("[" valueName "]")] "{" syntaxRule {syntaxRule} "}"
            | "syntax" "fragment" valueName "=" (valueName | ("contents" | "clauses") "(" valueName ")") ;
syntaxRule  = {string | valueName "=" valueName ["{" syntaxRule {syntaxRule} "}"]} "=>" body ";" ;
fieldType   = name ":" ty ;
ctor        = name ["(" csv(ty) ")"] ;
ty          = "_" | name ["<" csv(ty) ">"] | "{" csv(fieldType) "}"
            | "(" ty "," csv(ty) ")" | "fn" "(" [csv(ty)] ")" "->" ty ;
importName  = name | "|>" ;
fnDecl      = "fn" importName "(" [csv(declParam)] ")" ["->" ty] block ;
extDecl     = "extension" "fn" name "(" ["var"] param { "," declParam } [","] ")" ["->" ty] block ;
declParam   = pat [":" ["readonly"] ty] ["=" expr] ;
param       = pat [":" ty] ;
letDecl     = "let" param "=" expr ;
varDecl     = "var" name [":" ty] "=" expr ;
stmt        = letDecl | fnDecl | varDecl
            | "expect" pat "=" expr | assign | expr
            | "for" ["case"] pat "in" expr block | "while" condition block
            | "return" expr | "break" | "continue" | "yield" expr ;
block       = "{" { stmt } "}" ;
assign      = place ("=" | "+=" | "-=") expr ;
place       = name { "." name | subscript } ;
subscript   = "[" expr ["," "default" ":" expr] "]" ;
```

```ebnf
expr        = infix ;
closure     = "{" [(name | "(" [csv(param)] ")") "=>"] { stmt } "}" ;
infix       = prefix { binop prefix } ;
binop       = "??" | "|>" | "*" | "div" | "mod" | "%" | "+" | "-" | ".." | "==" | "!="
            | "<" | "<=" | ">" | ">=" | "in" | "and" | "or" ;
prefix      = ("-" | "not") prefix | atom { suffix } ;
suffix      = "(" [csv(arg)] ")" | "." name | subscript | "!"
            | "." receiverSyntaxName "{" clauseTokens "}"
            | closure ;
arg         = [name ":" | ".."] expr ;
atom        = literal | interpolatedText | name | "$" integer | "()" | "(" expr ")" | "(" expr "," csv(expr) ")"
            | "[" [csv(expr)] "]" | "{" [csv(field)] "}" | name "{" csv(field) "}"
            | ifExpr
            | "collect" block | query | closure
            | syntaxName [expr] "{" clauseTokens "}"
            | "#resource" "(" string ")" ;
condition   = ["case" pat "="] expr ;
ifExpr      = "if" condition block ["else" (block | ifExpr)] ;
field       = name ":" expr ;
literal     = integer | string | character | "true" | "false" ;
interpolatedText = quote textSegment interpolation { textSegment interpolation } textSegment quote ;
interpolation = "\(" ["debug" ":"] expr ")" ;
(* quote is a double quote. A textSegment is a possibly empty sequence of
   text characters and escapes from §2, ending before a quote or interpolation. *)
(* In the default prelude the match form expands the following syntax. *)
matchExpr   = "match" [expr] "{" arm { arm } "}" ;
arm         = pat ["where" expr] "=>" body ";" ;
body        = assign | expr | block ;
query       = ("count" | "any" | "all") pat "in" expr "where" expr
            | "sum" expr "for" pat "in" expr ["where" expr] ;
clauseTokens = (* tokens matched by the selected syntax clause *) ;
```

After a dot, recognize a visible receiver syntax form when its name is followed by a brace body. The prelude defines the parse and scan suffixes and the graph and digraph expressions. A brace following a header starts its body. Recognize a nominal record literal only for an uppercase type followed by field initializers. A bare brace with named fields is a record, and an empty brace in an expression is an empty map. Arm bodies can also use braces for statement blocks.

A closure uses the same syntax in expression and trailing position. `{ (a, b) => a }` takes two parameters. `{ ((a, b)) => a }` takes one tuple parameter. `{ () => 42 }` explicitly takes zero parameters. Without an explicit list, `$0`, `$1`, and so on name arguments of the innermost closure. The highest index used determines the arity, and skipped positions still count as parameters. Write indices in decimal without leading zeros. A trailing closure requires an explicit parameter list or a shorthand argument. To pass a trailing closure inside a loop or conditional header, use parentheses. For an empty map in an arm body write `({})`.

```ebnf
pat         = "_" | name | literal | "-" integer | "()"
            | "(" pat "," csv(pat) ")" | "{" csv(name) "}"
            | "[" [pat {"," pat} ["," ".." pat] | ".." pat] "]"
            | name "(" [csv(pat)] ")" ;
(* The prelude declares the pattern form with a sequence of recognition clauses. *)
textPatternExpr = "pattern" "{" rule { rule } "}" ;
rule        = seq ["=>" expr] ";" ;
seq         = term { term } ;
term        = [name "="] (string | name | "(" seq ")" | patternForm) ;
patternForm = syntaxName ["(" expr ")"] "{" clauseTokens "}" ;
```

| Binding strength, high to low | Operations | Association |
|---|---|---|
| Postfix | call, field, subscript, unwrap, trailing closure, parse, scan | left |
| Prefix | unary minus, `not` | right |
| Product / sum | `* div mod %`, then `+ -` | left at each level |
| Range | `..` | one per expression level |
| Zero or empty fallback | `??` | right |
| Comparison | `== != < <= > >= in` | one per level; use parentheses to combine |
| Boolean | `and`, then `or` | left at each level |
| Forward pipe | `\|>` | left |

For `value ?? fallback`, evaluate the left operand once. Evaluate and return the right operand only when the left is integer zero or has length zero. Both operands must agree in type. Lists, maps and text use their storage length. Other countable values supply a `len() -> Int` method or callable field. A leading or trailing `??` continues the expression across a line break.

The prelude exports the forward pipe from `std/core/function.rl`. Infix `value |> stage` calls the visible `|>` function with those two arguments in source order. The standard definition applies the unary stage to the value. A stage expression may produce a function. Use a closure to place the value among additional arguments, as in `x |> { scale($0, by: 4) }`. A leading or trailing pipe continues the expression across a line break.

The prelude function `choose(condition, yes, no)` accepts a `Bool` or `Int` condition. True or a nonzero integer selects `yes`. False or zero selects `no`. Both alternatives have the same type. Ordinary function argument evaluation applies. To run only the selected computation, pass zero-argument closures and call the result, as in `choose(n, { () => f(n) }, { () => g() })()`.

The prelude function `repeat(seed, step, stop: predicate)` applies `step` to the current state, beginning with `seed`. After each step it calls `predicate(round, previous, next)` with a one-based `Int` round number. It returns the first `next` accepted by the predicate. Each round calls each function exactly once.

### Structural parameter concepts

A parameter annotation can name an exported or local concept. Each method signature specifies its external labels, argument types and result. A standalone `_` in result position infers the result type separately for each implementation. A referenced concept contributes its requirements. Concept references use declaration order. Separate requirements with newlines or semicolons. `Self` denotes the receiver in requirement types. A `type` requirement checks whether its storage type can be formed, including hash-key obligations. The scalar witnesses `self < self` and `self == self` require ordering and equality.

```rl
concept Read<Item> { read(at: Int) -> Item }
concept SizedRead<Item> { Countable; Read<Item> }
fn first(xs: SizedRead<_>) { xs.read(at: 0) }
```

Both named functions and lambdas can use these annotations. A direct value-method call on an unconstrained, inferred receiver collects a requirement from the method name and call labels. The function body can use the declared operations on its abstract receiver. Every concrete use must satisfy all requirements, including ones unused in the body. A caller's argument determines inferred item types. Fields containing functions take precedence and take positional arguments. Otherwise select the defining type's method, observing visibility, or the extension visible at the concept declaration. The compiler checks the signature and stores the selected function in the compiled program for each receiver type. Read-only contexts check the possible method effects. Writable receivers have separate place semantics.

Concept arguments can name further concepts. For example, `concept Sortable { Iterable<Comparable> }` accepts a list, tree traversal or any other iterable whose items support ordering. Each call determines its own item type. A function taking `Iterable<Countable>` may call `len()` on every item.

On a constrained receiver, a promised method takes precedence. Otherwise a visible extension can be called when its body requirements follow from the declared bounds. Such a derived call uses the lexical extension, including its selected overload. A concrete field with the same spelling does not change that generic algorithm.

The prelude exports `Countable`, `Indexable<Key, Item>`, `IndexedSequence<Item>`, `Hashable`, `Iterable<Item>`, and `Comparable` from `std/core/concepts.rl`. [RE-0025](evolution/proposals/0025-structural-concepts.md) records the keyword and direct-import migration. A user iterator supplies `iter() -> fn() -> Option<Item>`. Each call to the returned function pulls one item. Exhaustion yields `None` and must be repeatable. Storage cursors capture a snapshot at creation, including Unicode scalar traversal for text and insertion order for maps and sets. A project iterator owns its traversal order and any effects of pulling. Loops and queries evaluate the domain once and stop pulling on early exit. The checker conservatively treats user cursor pulls as potentially effectful in a read-only context.

`IndexedSequence<Item>` combines `Countable`, `Indexable<Int, Item>` and `Iterable<Item>`. The author promises that `at(i)` yields traversal item i for every i in `0..len()`. The type checker verifies the signatures. Agreement between the implementations is a semantic obligation. An integer-keyed map indexes values and iterates key-value pairs, so its two item types do not agree.

### Module-defined syntax

A syntax fragment names a rule for reading source tokens. Fragments are compile-time declarations with their own namespace. A fragment can alias a previously declared or imported fragment. Only the trusted `std/core/fragments.rl` module can bind raw parser handlers. The default source vocabulary is `expr`, `ident`, `block`, `place`, `match_arm`, `text_pattern`, `many`, `statements`, `match_arms`, and `pattern_rules`. The host's prelude selects which names a project sees. A fragment and a brace form can share a spelling. In a capture position the compiler selects the fragment.

`contents(block)` derives a fragment from a braced block fragment. It consumes the rest of the enclosing body and produces one zero-argument closure. All captured statements share a scope. An empty body returns Unit. A captured return exits the closure. A captured break or continue needs a loop inside the closure. The shipped `statements` fragment uses this rule.

`clauses(text_pattern)` captures one or more recognition clauses, each with an optional projection and a final semicolon. `clauses(match_arm)` captures one or more guarded value-pattern arms with their final semicolons. Bindings in a clause are visible to its own guard and body. A projection that directly returns its sole clause-list capture preserves the caller’s lexical scope. Leading literal tokens do not change this rule. A receiver or another capture requires a projection call so that each supplied value is evaluated.

A declaration such as `syntax choose [expr] { arms=match_arms => arms; }` accepts either `choose { ... }` or `choose subject { ... }`. The first produces the projection value. The second evaluates the subject once before applying the projection to it. For a directly projected arm list the selected body executes in the caller’s control-flow context. A receiver form cannot also declare a prefix argument. The standard prelude supplies `match` and `pattern` through the same import mechanism as other forms.

A declaration introduces a named brace form for subsequent expressions in its module. Share it through selective imports or re-exports. Use `local syntax` to keep the form private. The prelude supplies exported forms implicitly. A visible syntax name followed by a brace takes precedence over a trailing closure. An ordinary call with parentheses keeps its meaning.

```rl
syntax bounds { lo=expr ".." hi=expr => (lo, hi); }
part 1 = bounds { 1 + 2 .. 9 }
```

This returns `(3, 9)`. Clauses beginning with a quoted word or punctuation token dispatch on that token. A single clause beginning with a capture (or an empty clause) is the fallback. Competing prefixes are a declaration error. Captures and quoted tokens consume the entire brace body. An expression followed by a literal separator stops before its first occurrence outside nested delimiters.

A receiver form such as `syntax matches(text) { rule=text_pattern => ...; }` is invoked as `value.matches { ... }`. The receiver evaluates before the captures. A final `text_pattern` capture reads a text pattern sequence into a lexical grammar value. A `block` capture supplies a zero-argument function. A `place` capture supplies an updater function taking a replacement callback. Capturing evaluates the keys once. Calling the updater reads the current slot once, applies the callback and writes back the result.

A final `rows=many { ... }` capture yields an ordered list of row projection results. Each row clause begins with a literal or an expression followed by a distinguishing literal. An empty body yields an empty list. Nested expressions retain their own delimiters. Row projections can refer to captures that precede the repeated capture, including the receiver. Earlier captures evaluate once. A row cannot redeclare an earlier capture name. Quoted parentheses and brackets must balance within each clause.

An `expr` capture evaluates once in source order. An `ident` capture reads a caller binding. A `match_arm` captures one `pattern => body` and builds a function accepting two callbacks. Applying it to `hit` and `miss` produces a unary matcher. A successful match evaluates the arm body with the pattern bindings and calls `hit(result)`. A mismatch calls `miss()`. Clause projections resolve in the declaring module and receive the captures as positional parameters. Captured expressions and arm bodies retain their source locations and lexical scope.

## 4. Types and bindings

The compiler recognizes six ordinary native data type names: `Unit`, `Bool`, `Int`, `Char`, `Array<T>` and `OrderedMap<K,V>`. Type declarations in the standard-library source supply the familiar collection, text and recognizer names. Literals and operators select their canonical standard type where applicable; a similarly named declaration in a project has its own nominal identity. Tuples, records, variants and functions are language-level type constructors.

A transparent alias introduces a type name with its target's identity. For example, `type Names = alias Array<Text>` permits an array of text wherever `Names` is expected. An alias may take type parameters and refer to a later declaration in its module. A cycle of alias expansions is a compile-time error. `type Flag = Raised` declares a nominal variant with one constructor.

The fields in `type Box<T> = opaque { value: T }` are private to the declaring module. Only code in that module may construct, destructure or access the record representation. Exported methods can expose the operations a caller needs. The bundled `Set<T>`, `Grid<T>`, `Graph<V>`, `Text` and `Pattern<T>` use this form. `Range` is an ordinary record with public integer fields `start` and `end`. The fieldless spelling `= opaque` declares an engine-backed nominal type and is restricted to `std/core/`. The runtime shim uses it for its bounded input cursor, `PatternInput`.

| Type or operation | Normative rule |
|---|---|
| Unit, Bool, Int, Char, Text | Unit has one value `()`. Int has arbitrary precision on both targets. Text indexes Unicode scalars. Equality uses exact scalar sequences, with no normalization. |
| Tuple, anonymous record | Tuple slots are ordered; record fields form an exact set of unique name/type pairs. Field order has no effect on record type or equality. |
| Named record, variant | Every declaration introduces a fresh type. Variant values carry a tag and the declared payloads. Importing a type preserves its identity. |
| Generics | Type parameters bind throughout their declaration. Check arity statically. Applications are invariant and nest to arbitrary finite depth, including `Grid<Grid<Int>>`. |
| Equality | Require equal operand types supporting equality. Compare records, tuples, variants, lists and grids recursively; grid dimensions participate. Sets compare membership; maps compare associations. An anonymous record and a named record cannot be compared. Functions and grammars have no equality. |
| Keys | Int, Bool, Unit, Char, Text, tuples, records and variants are hashable if all components are hashable. This includes Range, a record of two integers. Equal keys must hash alike. Source locations never affect equality or hashing. |
| Ordering | Int compares numerically; Char by scalar value; Text lexicographically by scalars. Ordered comparisons require the same ordered type. A project type can supply `before(other) -> Bool` for strict ordering. Reversing the operands gives `>`, and negating the opposite strict comparison gives the inclusive forms. |
| Scope | Lexical, with shadowing across scopes. Duplicate declarations within a namespace and scope are errors. Imported names obey the same rule. A prelude name may be shadowed in a project module. |
| Inference | Generate type and operation constraints from the body. Unify types including occurs-check. Generalize free type variables of immutable syntactic values that are absent from the enclosing type environment. Each use instantiates independently. |
| Value restriction | Immutable literals, constructors of syntactic values, lambda, named match and grammar values are syntactic values. Captured cells, mutable bindings, and call results remain monomorphic. In a `let` or `expect` pattern, names bound inside a named match or grammar application bind computed results and remain monomorphic. Other names in the same pattern follow the ordinary rule. Recursive references have one type inside their definition. |
| Overloads | Use receiver, arguments and expected result to select one applicable declaration. A shared spelling does not imply a common interface. Reject remaining ambiguity and unconstrained empty collections; the author may annotate. |
| Function calls | A plain parameter name is both the local binding and the optional call label. For example, `fn foo(a) { a }` accepts `foo(1)` and `foo(a: 1)`. Separate label prefixes are syntax errors. Destructured parameters and wildcards are positional. Bind positional arguments in declaration order and named arguments in any order. The receiver is supplied by the dot and evaluates once. A function value, including an aliased declaration, closure or bound method, takes positional arguments and requires its full arity. Standard-library extensions with reduced call forms follow §8. |

Evaluate each argument expression once in source order. A tuple unpacked with `..` supplies positional arguments. A record unpacked with `..` supplies named arguments to a direct declaration call. It may include extra fields when it supplies every required parameter still unbound at that point. If all required parameters are already bound, a record supplying only extra fields still evaluates once and adds no arguments. Unknown explicit labels, duplicate bindings, missing required parameters, and positional arguments after named arguments are compile-time errors. Imports and re-exports preserve declaration call information.

For functions, extensions, and closures with an `Option<T>` result, a written return value of type T is wrapped once in the defining Option's `Some` constructor. This applies to explicit returns, tail expressions, and their selected `if` branches and `match` arms. A result annotation, a known inline callback signature, or another return path producing an Option can establish the optional result. An already optional return must match the full result type. Write `Some(None)` for an explicitly present, absent payload. An unconstrained parameter that could already be the whole Option retains that inference. Annotate the parameter to select a specific payload type. Implicit Unit fallthrough and ordinary assignments and arguments keep their usual type rules.

A default expression evaluates once when its function declaration executes, in the surrounding scope. A call can omit that parameter when it invokes the declaration directly. A default cannot read parameters of a future invocation. A closure supplied as a default can receive those values explicitly when it is called.

Pattern recognition continues to check effects internally, including calls made through callbacks. See §6 for the restrictions on pattern tests and grammar projections.

In value and function annotations, each `_` represents a fresh inferred type. For example, `self: Counter<_>` requires the nominal counter type and lets its use constrain the key. Nominal type declarations must fully specify their field and payload types. Annotations are constraints and introduce no conversions. A function parameter pattern must match at every call or execution fails. Function types distinguish arities: fn((Int,Int)) takes one pair when followed by a result arrow, while fn(Int,Int) takes two arguments. No implicit casts. Type mismatch, unresolved names, writes through an immutable binding and unsupported operations are static errors. A type such as `Box<T>` may recursively contain values through variants or collections; each constructed runtime value is finite.

## 5. Evaluation and state

1. Evaluation is eager, left to right. `and` and `or` short-circuit. Conditions require Bool. `if` with an `else` unifies the result types. A one-branch `if` discards its body result and yields Unit.
2. A block returns its final expression; a block ending with a statement or an explicit statement semicolon returns Unit. `return` exits the nearest function. Assignments yield Unit.
3. `let` and `expect` require successful binding. Variables are mutable only when declared `var`. Copying a collection gives an independent logical value at every depth. Implementations may share storage. Closures capture lexical **bindings**; a captured variable is read at call time.
4. Lists, Text, tuples and grids use zero-based indexing. A tuple subscript requires a nonnegative integer literal in bounds and has the type of the selected slot. Bounds errors identify the index and bounds. A grid index is an integer pair; coordinate addition adds components. Text is immutable.
5. Read `d[k]` requires an existing key. Read `d[k, default: e]` evaluates `e` only on a miss and never inserts. Plain assignment inserts or replaces. A compound update resolves the place and key once, reads or evaluates its default, evaluates the right operand, then stores. Replacing a key retains its iteration position.

   For user-defined receivers, the checker resolves each subscript operation independently. A plain read calls `at(key)`. A defaulted read calls `lookup(key) -> Option<Item>` and evaluates its fallback in the caller on `None`. Membership calls `contains(key) -> Bool`. A write calls `updated(key, value) -> Self` and stores the returned receiver. These operations take positional arguments and follow ordinary method visibility and callable-field precedence. The prelude concept `Indexable<Key, Item>` promises a plain read.

   Plain assignment needs only the replacement operation on the final receiver. A compound assignment needs both the selected read and the replacement. Nested assignments evaluate keys from the root outward, then the right operand, and apply replacements from the leaf back to the root. Binding a mutating list or set method captures the keys once. Each later invocation updates the current value at that place.

6. Loops iterate a snapshot and introduce fresh bindings per iteration. Lists, text and ranges iterate in order, sets in insertion order, maps as insertion-ordered key/value pairs. `a..b` includes a and excludes b; it is empty when b ≤ a. `break` and `continue` target the nearest loop within the current function.
7. `collect` creates an eager list. `yield` appends once to the nearest enclosing collect in the current function. A query evaluates its domain once. Count includes repeated occurrences; sum adds Int terms. Empty count and sum yield 0; empty any and all yield false and true. Any and all short-circuit. Ordinary iteration requires a matching pattern; `for case` skips mismatches.
   A query preserves the enclosing source targets of `break`, `continue`, `return` and `yield` in its domain, filter and term. A source loop or function inside one of those expressions still establishes its own target.
8. For nonzero b, `a div b` is floor division and both `a mod b` and `a % b` yield `a - b*(a div b)`. Zero divisors fail. Int addition, subtraction, negation and multiplication preserve exact results. Postfix `value!` calls the receiver’s zero-argument `unwrap` operation. The Option implementation returns the payload of `Some` and reports a requirement failure at the postfix expression for `None`.

## 6. Pattern selection

| Pattern | Test and bindings |
|---|---|
| `_`, lowercase name | Accept any value of the inferred type. A name binds once; repeated binders in one pattern are invalid. |
| Literal, tuple, record | Test the literal, match corresponding tuple slots, or bind named fields. A record pattern can select fewer fields than the subject contains. |
| `[]`, `[a,b]`, `[a,..xs]` | Match an empty list, exact length, or a prefix and remaining list. |
| `Tag`, `Tag(p,…)` | Check nominal variant tag and match payloads. Arity is static. |
| `g(p)` for a grammar | Require a whole-text match, then match p against the capture. A grammar with Unit output permits `g()`. |
| `f(p)` for a named match | Evaluate f on the subject once, then test p on its result. If f aborts, propagate the error. |

1. Evaluate the subject once and test arms top to bottom. Each arm gets fresh bindings. After a pattern matches, evaluate its optional Bool guard once with the arm bindings. A false guard proceeds to the next arm. Guards follow the surrounding effect rules. Commit to the first full match with a successful guard. A body failure aborts the run. The checker requires complete coverage. Use an explicit wildcard when the arms cannot prove coverage.
2. `match { … }` constructs a unary function implementing the same dispatch. Check coverage over Bool, Unit, nominal variants, tuples, and list shapes. Open or active patterns do not establish coverage by themselves. A guard counts toward coverage only when it is absent or the literal true. Ordinary let bindings and function parameters require irrefutable patterns. Use expect for a partial binding that fails on mismatch.
3. Pattern tests and grammar projections may read captured state. They may compute using fresh local storage. They may never write a pre-existing cell, issue output, or read a host resource. Check effects transitively; reject a call in pattern position unless its effects can be proven safe. An arm body outside pattern evaluation uses ordinary effect rules.

4. `if case pat = subject` evaluates the subject once and makes its bindings available in the successful branch. Without an else the result is Unit. `while case pat = subject` reevaluates the subject once per test and creates fresh bindings each time. The first mismatch ends the loop. Both propagate fatal pattern errors.

## 7. Text recognition

A recognizer starts at a scalar boundary inside a bounded text region. Its outcomes are **match** (new cursor and value), **mismatch** (furthest position and expectations), and **fatal error**. Only mismatch permits another alternative. Whole-region recognition requires the cursor to reach the region end.

An in-scope syntax form can serve as a term when its projection produces `Pattern<T>`. Its declaration determines the body tokens. A receiver form takes one parenthesized expression before the brace. Evaluate the read-only projection when the matcher reaches the term, and match the returned grammar within the current boundary. The term captures its result. Repetition, line, section and word forms below are exported from the standard library. The canonical `Pattern<T>` holds a read-only recognizer function. Its declaring module must initialize that field with a read-only driver and may not reassign the field. A fatal error in a driver propagates.

```rl
syntax csv { field=text_pattern => pattern { sep(",") { field }; }; }
part 1 = "1,2\n3,4".parse { lines { csv { int } } }
```

| Form | Consumes | Produces |
|---|---|---|
| Quoted text | Exact scalars, including spaces | No capture |
| `int` | Optional ASCII + or -, then one or more ASCII digits; greedy | Exact decimal Int |
| `ident` | Identifier shape from §2; keywords permitted in input data | Text |
| `hspace` | One or more spaces or tabs | No capture |
| `rest` / `chars` | Remaining region | Text / List<Char> |
| `a b` | a followed by b | Positional captures: zero → Unit, one → value, several → tuple |
| `x=a y=b` | Same sequence | Record with named fields. Omitted punctuation produces no fields. Reject duplicate names, binding a noncapturing term, or mixing named and positional captures. |
| `seq => expr;` | seq | Result of expr with clause bindings in scope. All clause result types must unify. |
| `many { p }` | Greedy consecutive p | List of values; stops at first mismatch |
| `sep(",") { p }` | Zero or more p separated by a nonempty Text value | List. Once a separator matches, require the next item or make the entire sequence mismatch. |
| `line { p }` / `lines { p }` | One line / every remaining line | One result / list. Each line is a bounded whole-match region. |
| `words { p }` | Space/tab-delimited tokens within one line | List; ignore leading/trailing horizontal space, require each token to match fully |
| `section { p }` / `sections { p }` | One / all remaining blocks of nonempty lines | One result / list. Empty lines separate blocks; skip runs of empty separators. Match each block fully. |

- An empty separator raises a requirement error at the invoking term when reached.
- Recognize LF and CRLF as line endings. The endings are outside the bounded line body. Empty text has zero lines; a final line ending creates no phantom line. A line containing spaces is data. A bare CR is ordinary input text.
- Each grammar clause starts at the same original cursor. Run the capture projection after the clause has recognized its input and passed its own boundary check. Select the first successful clause. At a whole-grammar call, apply the end check **before** committing that grammar's outer clause. An already successful nested prefix invocation stays committed. A bare named grammar used as the only term of a whole-region adapter (`parse`, `line`, etc.) receives whole-region mode directly. Parentheses preserve the mode. Example: for clauses `"a" => 1;` and `"ab" => 2;`, parsing `ab` with that grammar yields 2; embedding it before literal `"!"` tries the first clause as a prefix.
- `text.parse { seq }` requires one whole match. `text.scan { seq }` finds nonoverlapping prefix matches. On mismatch advance one scalar from the **candidate start**. On success continue at the match end. A repeated or scanned success consuming zero scalars is a grammar error; invalid recursion re-entering the same rule at the same offset and boundary also fails. An invalid rule that is never reached has no dynamic effect. A compiler may warn before execution; a reached violation must report run/grammar on every target.
- Fatal projection errors always propagate. When all alternatives mismatch, report the furthest offset; merge expectations at equal offsets. Spans are diagnostic metadata and never affect the captured value.

The prelude defines `chars` as `pattern { t=rest => scalars(t); }`. The functions `scalars` and `from_scalars` in `std/core/text.rl` preserve the underlying resource location until the scalar array is edited. The module `std/patterns/tokens.rl` exports `words_by(delimiters, rule)` for project-defined terms. It applies the one-line rules of `words` using the individual Unicode scalars in the delimiter text. Runs of delimiters contribute no empty tokens. An empty delimiter set takes a nonempty line as one token.

## 8. Standard library contract

The compiler supplies scalar operations, checked storage, bounded recognition, source spans and host bundle lookup. Only `std/core/intrinsics.rl` can bind raw runtime symbols. Only modules under `std/core/` can import that file and call its intrinsics. Raw bindings cannot be re-exported. Only `std/core/fragments.rl` binds raw parser handlers. Its exported fragments are available through ordinary imports. The host supplies library files separately from project files on both targets.

The shipped `std/prelude.rl` contains only selective re-exports. Core has no dependencies on higher layers. The remaining modules use explicit imports and the same declaration and call rules as projects. The [standard library source guide](https://github.com/yabalaban/ravel-lang/blob/main/std/README.md) lists the allowed dependencies. See [RE-0039](evolution/proposals/0039-standard-library-layers.md) for direct-import changes.

`std/core/match.rl` defines value-pattern dispatch. `std/core/pattern.rl` owns `Pattern<T>`, `pattern`, `parse` and `scan`. The `std/patterns/` modules implement repetition, separators, lines, sections and tokenization. A project may import `make_pattern` from core. Its read-only driver receives an opaque `PatternInput` and half-open UTF-8 byte bounds and returns the next byte offset and capture. Offsets outside the region or inside a scalar fail with `bounds`. Input operations are valid only during the corresponding callback. Nested recognition suspends the outer input and restores it on return. Using an inactive input fails with `grammar`.

`extension fn f(self: T, …)` defines a receiver-first extension. `xs.f(a)` passes `xs` first. A method annotated with a nominal type declared in its own module belongs to that type. Importing or re-exporting the type carries its exported methods. Other extensions are lexical, including extensions on native storage, aliases, imported types and concepts. Import a lexical extension by name to bring its call forms into scope. A method name can also select exported methods of that name on nominal receivers. Explicit imports shadow the corresponding prelude family. A visible field takes precedence over a method. An extension never grants access to another module’s opaque representation.

The primitive calling convention inside a particular compiler/library pair is private. The following public operations are portable. T, U, K and S are signature metavariables. Hashable constraints apply to keys and search states.

A writable extension declares a named first parameter with `var`, for example `extension fn bump(var self: Box) { self.n += 1 }`. This is available to project and library modules. Selection requires a writable place, including for a saved method. Evaluate the receiver path before the arguments and retain its evaluated keys. A saved method acts on the current receiver. Native storage is projected directly. A computed subscript supplies a local value for each call and receives one `updated` on normal or early return. Capturing this local value does not extend the writeback beyond the call. A writable extension cannot satisfy a value-receiver concept requirement. See [RE-0038](evolution/proposals/0038-writable-receivers.md).

Named functions and extensions can require a read-only callback, as in `fn apply(f: readonly fn(Int) -> Int) { f(1) }`. Each actual callback must be provably free of printing, resource reads and writes to captured state. The callback may mutate fresh local state. Nested closures can rely on a declared contract.

| Family | Operations | Contract |
|---|---|---|
| Size and membership | `len()`, `contains(x)`, `indices()`, `x in xs` | Int size; membership by equality (keys for maps); `indices()` returns `0..len()` for an indexed sequence. |
| Sequences | `map(f)`, `filter(f)`, `filter_map(f)`, `zip(ys)`, `adjacent_pairs()`, `windows(k)` | Eager lists in traversal order. Filter-map calls the callback once per element and collects the payloads of `Some` results. Zip creates both cursors, pulls left first, and stops when either is exhausted. If the right side ends first, one unmatched left item has been consumed. Pairs/windows omit incomplete tails; require k > 0. |
| Pair combinations | `xs.pairs()`, `xs.pairs(by: key)` | A lazy iterable. Each new item pairs with earlier positions in encounter order, producing (earlier, later). A key function restricts pairs to equal hashable keys and runs once per item consumed. Each traversal starts a fresh cursor. |
| Cartesian power | `xs.cartesian(repeat: n)` | Lazy iterable of length-n lists in source order, with the rightmost position varying fastest. Each position may reuse any source item. Zero yields one empty list. A negative count fails. |
| Search | `index_of(source, needle)`, `source.index_of(needle)` | Accept any Iterable whose items support equality with the needle. Return the zero-based position of the first equal item as `Some(Int)`, or `None` on exhaustion. Text positions count Unicode scalars. Maps yield key/value pairs in insertion order. |
| Traversal | `find(predicate)`, `enumerate()`, `flat_map(f)` | Find stops on the first match and returns an Option. Enumeration produces zero-based index/item pairs. Flat-map visits each inner iterable in order. The latter two return lists. |
| List and keyed collections | `reversed()`, map `lookup(key)`, `keys()`, `values()`, set `union(other)`, `intersection(other)` | Reversal returns a list. Lookup distinguishes a missing key from a stored None. Key and value lists use insertion order. Union appends new right-hand elements to the left set's order. Intersection retains left-hand order. Both return new sets. |
| Reduction | `sum(xs)`, `min()`, `max()`, `to_set()`, `count_distinct_by(f)` | Exact Int sum; both extrema require nonempty ordered input and retain the first tie; distinctness uses hashable values/keys. |
| Mutation | list `push(x)`, `pop_last()`; set `add(x)` | Mutable receiver required. Push/add return Unit. Pop removes and returns the last element or fails on empty. |
| List copies | `xs.appending(item)`, `xs.drop_last()` | Return a list with one item added at the end or the last item removed, preserving the source. Dropping from an empty list returns an empty list. |
| Construction | `set(xs)`, `map()`, `[]`, `{}` | Elements inferred from context; empty map literal takes Map type. Option<T> supplies None and Some(T). |
| Lazy selection | `xs.select { pat where test => value }` | The guard is optional. Each cursor pulls until the next successful arm or exhaustion. Opening a new cursor reruns the selection. The receiver is evaluated once at construction. |
| Unfolding | `unfold(seed, step)`, `seed.unfold(step)` | Build a list eagerly. Call `step(state)` on the seed first. Each `Some((item, next_state))` appends one item and advances the state. The first `None` returns the list. The state and item types may differ. |
| Cycling | `cycled(start, next, stop = { _ => false })`, `xs.cycled(stop = { _ => false })` | Each cursor lazily produces successive states beginning at `next(start)`, or repeats the traversal order of an Iterable, opening a fresh cursor per lap. The first item satisfying `stop` ends the cursor before that item is yielded. An empty lap ends the cursor. |
| Bounded traversal | `take(n)` | Eager prefix. Negative n fails. Zero skips cursor creation. Positive n visits at most n items without pulling a successor. |
| Text construction | `text(chars)`, `pieces.join(separator)`, `s.slice(lo..hi)` | Construct text from scalar or text traversals in encounter order. Slice requires 0 ≤ lo ≤ hi ≤ scalar length and preserves the resource location. |
| Key removal | `set.remove(key)`, `map.remove(key)` | Mutable receiver, Bool result. Preserve survivor order. Reinserting appends. |
| Grids | rows.grid(), grid[(x,y)], contains_pos(pos), only_position(value), grid.enumerate(), grid.enumerate(keep) | Equal row widths required; empty grid is 0×0. Origin top left. `only_position` requires exactly one equal cell. Enumeration returns a list of `((x, y), tile)` pairs in row-major order. When supplied, `keep(tile)` runs once per cell and only true results retain the pair. Nested grids have independent shapes. |
| Directions | North, East, South, West; left(), right(), step() | Quarter turns. East step (1,0), south (0,1); west and north are their negatives. |
| Stored graphs | graph, digraph, neighbors(v) | Uniform hashable vertex type. Undirected edges use `--`, directed use `->`. Endpoints are inserted once in encounter order; duplicate edges collapse. An isolated vertex has no neighbors. Asking for an unknown vertex fails. |
| Graph inspection and construction | `arcs()`, `vertices()`, `has_vertex(v)`, `has_edge(a,b)`, `graph(vertices: vs, edges: es)`, `digraph(vertices: vs, edges: es)` | Visit explicit vertices then edge endpoints in encounter order. Membership returns false for missing vertices. Edge input is an iterable of vertex pairs. Arcs enumerate ordered source/neighbor pairs, including both directions of an undirected link and one entry per self-loop. |
| BFS | bfs(start, neighbors), distance_to(v), path_to(v) | FIFO in neighbor order. Results are Option<Int> and Option<List<S>>. Start distance is 0; a path includes both endpoints. Discover each vertex once. Path and distance methods take BFS results. Reconstructing an edited parent chain checks that distances decrease by one per edge. |
| Weighted search | edge(to, cost: n), dijkstra(start, moves, goal: pred) | Each expanded edge must have positive Int cost. `try_dijkstra` returns None if no goal is reachable and Some(routes) on success. Invalid moves still fail. Queue ties follow insertion order. Retain all distinct equally cheap predecessors and all goal states tied for minimum cost. |
| Routes | routes.cost, states_on_any_best_path() | Fail if no goal is reachable. Return exact minimum cost or the union of states on all minimum-cost paths, including endpoints. |
| Failure | fail(message) | Abort at the call; may occur in any result-type context. |

### Source library queries and traversal

- `Grid.width()` and `Grid.height()` return the dimensions. A zero-width grid retains its number of rows. `Grid.lookup((x, y))` returns `Some(cell)` in bounds and `None` out of bounds. A defaulted subscript uses this lookup and evaluates its fallback only on absence.
- `xs.windows_view(k)` requires positive `k`. Each new cursor begins at the start, fills its first window on demand, and pulls one item per following window. No partial windows are yielded. Returned lists are independent logical values. `windows(k)` materializes all complete windows eagerly.
- `Option<T>` offers `map`, `and_then`, `unwrap_or` and `unwrap_or_else`. The last calls its thunk only for `None`. `Result<T, E>` is a nominal variant with constructors `Ok(T)` and `Err(E)`, and offers `map`, `and_then` and `map_error`.
- Text prefix and suffix checks compare Unicode scalars. `trim()` removes spaces, tabs, carriage returns, and line feeds at either end. `split_on(ch)` retains all fields, including empty fields at the ends or between adjacent separators.
- A Dijkstra result exposes `best_cost()`, `best_goals()`, and `best_path()`. The path uses the first discovered minimum-cost goal and first recorded predecessor at each step, including both endpoints. The existing all-best-path state query retains its tie semantics.

### Current prelude additions since v0.1.0

`xs.fold(seed, step)` is a seeded left fold over any receiver that supports `for` iteration (§5). Given an item type `T` and seed type `S`, the callback has type `fn(S, T) -> S` and the result has type `S`. Evaluate the receiver, seed and callback once in call order. Start with the seed and call `step(state, item)` once per item in the receiver’s iteration order, passing each result to the next call. For an empty receiver return the seed without calling the callback. Callback failures abort the run at the failing operation.

### Counters and stable ordering on main

`order { descending key }` and `order { ascending key }` pair a key function with a comparison. Supply a custom strict weak ordering with `order { key using before }`. The library form creates an ordinary record with callable fields `key` and `before`. A finite iterable accepts `xs.rank(ordering)` and `xs.rank(ordering, first: n)`. Keys are evaluated once per item in encounter order, or never for a zero limit. Equivalent keys retain encounter order, including at the cutoff. A negative limit fails before pulling any item.


`counter(xs)` counts a finite iterable of hashable keys and returns the nominal type `Counter<K>`. Reading `c[k]` returns its integer frequency, or zero for an unseen key without inserting it. Counter subscripts are read-only: `c[k] = v`, compound writes and `c[k, default: v]` are compile-time errors. Map subscript semantics in §5 remain available for a mutable tally.

| Operation | Result and order |
|---|---|
| `c.items()` | A list of distinct `(key, frequency)` pairs in the order each key first appeared. |
| `c.most_common()`, `c.most_common(n)` | Pairs in decreasing frequency. Equal frequencies retain first-seen order, including ties at the cutoff. Omitting `n` returns all pairs. |
| `c.least_common(n)` | Up to `n` pairs in increasing frequency. Equal frequencies retain first-seen order, including ties at the cutoff. |
| `xs.sort()`, `xs.sort(key: f)` | A new list of input items in ascending order. The default key is the identity function. Equal keys preserve the source iteration order. |
| `xs.sort(first: n)`, `xs.sort(key: f, first: n)` | The same first `n` items as the full stable ordering. A cutoff larger than the input length returns all items. Sorting leaves the receiver unchanged. |

The limit for either operation must be a nonnegative `Int`; a negative limit fails at runtime and zero returns an empty list. For a positive sort limit or an unlimited sort, compute the key once per source item in iteration order. For a zero limit, make no key calls. Sort keys must have the same ordered type (§4). To rank pairs by decreasing frequency, pass the unary key `match { (_, freq) => -freq; }`.

Every extension family declares the full signature first. Its declarations must agree on export visibility and on the receiver name, annotation and mutability. A reduced signature retains an ordered subset of its parameters after the receiver. For a reduced call, bind positional arguments to the leading slots of the full signature and match named arguments by name. Select the overload containing those slots in declaration order, including slots from a statically typed unpack at a known receiver. For example, `xs.sort(f)` and `xs.sort(key: f)` supply the key. Use `xs.sort(first: n)` to supply only the limit. The full form also accepts positional and mixed calls under the ordinary argument rules. A bound method reference such as `xs.sort` has the canonical full function shape, taking the key and limit. Record field lookup takes precedence over an extension of the same name. Structural requirements distinguish method call shapes and preserve field visibility at the original use. The checked witness selects the callable field or extension, arranges named arguments, and supplies omitted defaults. An inferred structural call with no known signature requires explicit argument slots.

### Output and formatting

The prelude exposes three concepts from `std/core/output.rl`. A public extension on a nominal type in its defining module can supply `encode()`, `display()` or `debug()`. These methods take only a value receiver and must be read-only. A lexical extension cannot override automatic output. Generic callers retain output requirements until their concrete argument types are known.

- `Encode` projects a value to data. `encode(x)` or `x.encode()` requests one projection. The default is identity. A part recursively encodes the result, including keys, values and other nested components. The checker rejects cyclic projections, functions, unrepresented opaque values and private nominal types from imported modules anywhere in the resulting data. An encoder may omit implementation fields that cannot themselves be encoded.
- `Display` produces `Text` for interpolation and `display(x)`. Scalars use their text, lists use brackets, tuples use parentheses, maps and records use braces, and variants use the constructor name and any arguments. Components display recursively. Opaque values other than `Text` require a method. Functions cannot be displayed.
- `Debug` produces `Text` for explicit diagnostic formatting and `debug(x)`. The fallback samples stored data and hides opaque fields. The debugger always uses this bounded, non-executing inspection path, even if a custom method exists.

Re-entering the same formatter on an equal receiver during interpolation is a runtime requirement failure. An error during projection or formatting aborts the run like any other expression error.

`print(value)` evaluates its argument once, emits its display text followed by a newline, and returns Unit. Printing is a host effect and is forbidden in read-only contexts. The CLI streams each call to stderr before evaluation continues. It writes the parts JSON to stdout on success and a diagnostic JSON object on the last line of stderr on failure.

## 9. Failure and diagnostics

A static error prevents execution. The first dynamic error ends the run. Programs have no exception recovery. Host cancellation and resource exhaustion are distinct host outcomes; neither may produce a successful partial result.

| Field | Requirement |
|---|---|
| phase | `compile` or `run` |
| code | Stable category: `syntax`, `module`, `type`, `effect`, `resource`, `parse`, `match`, `bounds`, `key`, `arithmetic`, `grammar`, or `requirement` |
| source | Logical module path and half-open source span of the failing operation |
| message | Human-readable violated requirement, including relevant key, bounds, divisor, subject or expected input |
| data | For source-backed input mismatches: logical resource path, half-open data span, excerpt, and expected items. For a missing resource include its logical path in the message. |
| coordinates | 1-based line and scalar column, including an empty span at EOF. CRLF counts as one line break. At a mismatch underline the first unexpected scalar (or the maximal remaining suffix for an end check). Native and Wasm agree on source and data positions. |

A debugger must be able to associate a stop with a module and source span and inspect bound locals and captures. Bytecode, optimization strategy, debug protocol, diagnostic wording, and memory representation are implementation choices.

## 10. Required WebAssembly target

**Release gate:** ship a native toolchain, the Ravel compiler running inside a browser WebAssembly module, and the ability to compile an arbitrary valid project bundle to an executable WebAssembly module. Both compilers accept the same UTF-8 sources, imports and standard library. The browser must compile and run offline after its assets are loaded. A server compiler or a native-only executable does not satisfy this gate.

| Interface | Required behavior |
|---|---|
| Compile | Given entry, project sources and trusted standard-library sources, return diagnostics or bytes that pass WebAssembly validation. Resources are supplied later. |
| Executable | A standalone WebAssembly core module with unshared 32-bit linear memory. Runtime support may be linked into the artifact. No WASI, filesystem, networking, shared memory or JavaScript evaluation dependency. |
| Host | A thin JS adapter may instantiate modules, move bytes, display diagnostics and cancel execution by terminating a worker. Language-level typing, parsing and execution must work in Wasm. |
| Equivalence | Native and Wasm must produce the same ordered part values, or the same error phase, category, and relevant spans. Never pass a Ravel Int through a lossy JS Number conversion. |

**Executable ABI v1.** One fresh instance per run, with an empty import object. The module exports `memory`, `ravel_alloc(i32) → i32`, `ravel_run(i32, i32) → i32`, and `ravel_result_len() → i32`. Offsets and lengths are unsigned byte counts. The host allocates and copies the UTF-8 request into memory, calls run with its offset and length, then copies exactly result_len bytes from the returned offset. Reacquire memory views after calls that may grow memory. The result remains valid until the host drops the instance. Input-dependent language failures must return diagnostics through this interface. An invalid ABI request is a host error.

**Request:** JSON object `{"resources":{"relative/path":"text"}}` using canonical bundle paths. Empty input uses `{"resources":{}}`. Sources and resource names and contents must be valid Unicode text.

**Success:** JSON object `{"parts":[{"label":"1","value":{"Int":"9223372036854775808"}}]}`. Labels and Int values use canonical signed decimal strings (no leading zeros or plus, zero spelled `0`). **Failure:** `{"error":{...}}` with §9 fields. A span is `{"path":"main.rl","start":[line,column],"end":[line,column]}`; data adds `excerpt` and an array `expected`. JSON object member order carries no meaning.

After a program prints, a buffered run includes a `printed` array of strings, one per call, without the added newline. Success and debugger pause reports carry the array at the top level. Runtime diagnostics carry it inside `error`. Debugger replay returns the transcript from the start of the run through the current stop. Omit the field when no calls have printed.

The JSON below specifies the executable boundary only. Browser compiler packaging may have its own byte-level ABI; its public adapter must accept an entry path and two path-to-source maps (project and trusted library) and return either Uint8Array module bytes or compile diagnostics. The native compiler must expose the same compile operation for offline builds.

Each encoded part value is a one-key object. The possible keys are `Unit`, `Bool`, `Int`, `Char`, `Text`, `Tuple`, `List`, `Map`, `Record` and `Variant`. Unit carries null, Bool carries a JSON boolean, Int carries a decimal string, and Text and Char carry strings. Tuple and List carry arrays of encoded values. Map carries an array of encoded `[key,value]` pairs in iteration order. A Record carries `{"type":null,"fields":{...}}` for an anonymous record or the declaring module path plus `::Name` as its type for a nominal record. A Variant carries `{"type":"module.rl::Name","tag":"Tag","args":[...]}`. Fields and arguments encode recursively. Canonical type identifiers are independent of generic arguments.

The library projects a Set to a List in insertion order, a Grid to a List of row Lists, and a Range to an anonymous Record with Int fields `start` and `end` (exclusive). This changes the JSON contract for existing hosts. The executable entry points are unchanged. See [RE-0040](evolution/proposals/0040-output-protocols.md).

## 11. Conformance

Run the same source and resource bundles on native, browser-hosted compilation, and the emitted module ABI. For a negative case assert its phase, category, and indicated source/data location. Diagnostic wording is free. Host limits are excluded from semantic comparisons.

| ID | Probe | Required observation |
|---|---|---|
| C01 | examples/depths | Parts 1, 2 equal 2, 1 |
| C02 | examples/assembly (two modules) | Part 1 equals 6 |
| C03 | examples/maze (tied routes) | Parts 1, 2 equal 3006, 13 |
| C04 | Arithmetic: 9223372036854775807 + 1; -1 div 5; -1 % 5 | Exact results 9223372036854775808, -1, 4 |
| C05 | Point grammar on 01,2; 1.2oops; 1,2oops | Fields 1 and 2; parse errors at columns 2 and 4 |
| C06 | 0,0 matches two arms; a fallback covers other input | First matching arm alone executes |
| C07 | Pattern helper mutates a captured variable | Compile/effect error |
| C08 | Named Point vs anonymous record; same anonymous fields in reversed order | Compile/type error; true |
| C09 | Box<Grid<Grid<Int>>>; Box<Int,Text> for unary Box | Valid nested lookup; compile/type error on wrong arity |
| C10 | Copy nested grid then mutate copy; read captured var after reassignment | Snapshot retains old value; closure sees new one |
| C11 | Missing dictionary key; defaulted hit with failing fallback | Run/key error; fallback never runs |
| C12 | Defaulted read on missing key then compound update from zero | Map remains empty after read; update inserts one |
| C13 | Diamond import; import cycle; missing import | Shared module initializes once; both invalid bundles fail before execution |
| C14 | Compile once, instantiate twice with different resource text | Same artifact returns fresh independent answers |
| C15 | CRLF data and multibyte scalar before error | Native and Wasm agree on scalar column and logical resource span |
| C16 | Whole recognition vs nested prefix choice (§7) | Whole `ab` selects second clause; prefix use commits to first |
| C17 | Inspect and instantiate emitted bytes offline | Valid Wasm, zero imports, required exports; C01–C03 run through ABI v1 |

A documentation build or a transcript of expected results does not establish target conformance. Run the executable ABI probes with `node scripts/check-wasm.mjs <artifact-directory>`. The directory contains depths.wasm, assembly.wasm and maze.wasm built from the matching examples. Record compiler version, standard-library version, host, and observed results for a release.

[RE-0020](evolution/proposals/0020-stdlib-review.md) also specifies caller attribution for standard-library failures, compact generic initializers, read-only ordering records and the unlimited `least_common()` overload.
