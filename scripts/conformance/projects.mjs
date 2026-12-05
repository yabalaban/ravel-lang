// Each observation is an independent oracle. Fixtures with multiple inputs compile once.
import {readFile, readdir} from 'node:fs/promises';
import {readLibrary} from '../stdlib.mjs';

export const int = n => ({Int: String(n)});
const bool = v => ({Bool: v});
const text = v => ({Text: v});
const list = (...items) => ({List: items});
const tuple = (...items) => ({Tuple: items});
const ints = (...xs) => list(...xs.map(int));
const intPairs = (...xs) => list(...xs.map(([a, b]) => tuple(int(a), int(b))));
const record = fields => ({Record: {type: null, fields}});
const answers = (...values) => ({parts: values.map((value, i) => ({label: String(i + 1), value}))});
const run = (expect, resources = {}) => ({resources, expect});
const err = (phase, code, source = {}, data) => ({error: {phase, code, source, ...(data && {data})}});
const at = (line, path = 'main.rl') => ({line, path});
const inputAt = (start, end) => ({path: 'input.txt', start, end});
const project = (id, title, main, ...runs) => ({id, title, files: {'main.rl': main}, runs});
const staticCase = (id, title, main, code, source, moreFiles = {}) => ({
    id, title, files: {'main.rl': main, ...moreFiles}, invalid: err('compile', code, source),
});
const input = value => ({'input.txt': value});
const errRun = (code, source, data) => err('run', code, source, data);

const witnessCallbacks = `type Runner = {value: Int}
extension fn visit(self: Runner, run: fn(Int) -> Int, ignored: fn(Int) -> Int) { run(self.value) }
fn use(runner, used, unused) { runner.visit(ignored: unused, run: used) }
var calls = 0
let dirty = { value => calls += 1; value }
let clean = { x => x + 1 }
`;
const callWitnessInPattern = (used, unused) => witnessCallbacks
    + `let p = pattern { int => use(Runner {value: 2}, ${used}, ${unused}); }
part 1 = "1".parse { p }
part 2 = calls`;

async function example(id, name, ...runs) {
    const dir = new URL('../../examples/' + name + '/', import.meta.url);
    const files = {}, resources = {};
    for (const path of await readdir(dir)) {
        if (path === 'expected.txt') continue;
        const content = await readFile(new URL(path, dir), 'utf8');
        (path.endsWith('.rl') ? files : resources)[path] = content;
    }
    const expected = (await readFile(new URL('expected.txt', dir), 'utf8')).trim().split(/\r?\n/).map(int);
    return {id, title: name, files, runs: [run(answers(...expected), resources), ...runs]};
}

// A complete replacement library with different public names. Imports and
// re-exports exercise both the parser environment and ordinary module loading.
const alternateSyntax = {
    'std/core/text.rl': 'export type Text = opaque { scalars: Array<Char> }',
    'std/core/intrinsics.rl': 'export type PatternInput = opaque',
    'std/core/pattern.rl': 'import { PatternInput } from "./intrinsics.rl"\nexport type Pattern<T> = opaque { run: fn(PatternInput,Int,Int) -> (Int,T) }',
    'std/core/fragments.rl': `export syntax fragment expression = __expr
export syntax fragment sequence = __pattern
export syntax fragment arm = __arm`,
    'std/dialect/clauses.rl': `import { sequence, arm } from "../core/fragments.rl"
export syntax fragment rules = clauses(sequence)
export syntax fragment cases = clauses(arm)`,
    'std/dialect/forms.rl': `import { expression } from "../core/fragments.rl"
import { rules, cases } from "./clauses.rl"
export syntax recognize { result=rules => result; }
export syntax choose [expression] { select=cases => select; }`,
    'std/prelude.rl': 'export import { Text } from "std/core/text.rl"\nexport import { Pattern } from "std/core/pattern.rl"',
};

export async function projects() {
    return [
        project('Closure01', 'one closure grammar for explicit, shorthand and trailing calls', `let add = { (a, b) => a + b }
let one = { ((a, _, _)) => a }
part 1 = add(3, 5)
part 2 = one((13, false, "unused"))
part 3 = [("unused", 21)].map { $0[1] }[0]
part 4 = { $1 }(false, 34)`, run(answers(...[8, 13, 21, 34].map(int)))),
        staticCase('Closure02', 'tuple projection checks bounds during checking',
            'part 1 = (1, false)[2]', 'type', at(1)),
        staticCase('Closure03', 'tuple projection requires a literal index',
            'let index = 0\npart 1 = (1, false)[index]', 'type', at(2)),
        project('Coverage01', 'nested variant, tuple and list matches cover every constructor', `type Flag = Absent | Present(Bool)
let classify = match {
    (Absent, _) => 0;
    (Present(false), _) => 1;
    (Present(true), []) => 2;
    (Present(true), [_, .._]) => 3;
}
part 1 = classify((Present(true), [1,2]))`, run(answers(int(3)))),
        staticCase('Coverage02', 'closed match requires a missing variant',
            'part 1 = match Some(true) { Some(_) => 1; }', 'type', at(1)),
        staticCase('Coverage03', 'a guarded wildcard cannot establish coverage',
            'let cond = false\npart 1 = match true { _ where cond => 1; }', 'type', at(2)),
        staticCase('Coverage04', 'ordinary bindings must be irrefutable',
            'let Some(x) = Some(5)\npart 1 = x', 'type', at(1)),
        staticCase('Coverage05', 'function parameter patterns must be irrefutable',
            'fn first([x, .._]) { x }\npart 1 = first([1])', 'type', at(1)),
        project('Coverage06', 'expect retains explicit partial binding',
            'expect Some(x) = Some(5)\npart 1 = x', run(answers(int(5)))),
        project('SyntaxScope01', 'a trailing shorthand parameter is visible through a nested match', `part 1 = [1].map { match 1 { n => $0+n; } }
part 2 = [1].map { match 1 { n => { let m = $0; m+n }; } }`, run(answers(ints(2), ints(2)))),
        project('SyntaxScope02', 'an optional-head clause can start with record-like tokens', `syntax addby [expr] { "by" ":" n=expr => { x => x+n }; }
let plus = addby { by: 2 }
part 1 = plus(3)
part 2 = addby 3 { by: 2 }`, run(answers(int(5), int(5)))),
        project('SyntaxScope03', 'trailing calls apply to a syntax result instead of the projection helper', `syntax make { => { f => f(2) }; }
part 1 = make {} { $0+1 }
part 2 = (make {}) { $0+2 }`, run(answers(int(3), int(4)))),
        project('SyntaxScope04', 'repeated rows see preceding captures evaluated once', `let factor = 9
var calls = 0
fn next() { calls += 1; 2 }
syntax scale { factor=expr ":" xs=many { x=expr ";" => x*factor; } => xs; }
part 1 = scale { next(): 3; 4; }
part 2 = calls`, run(answers(ints(6,8), int(1)))),
        staticCase('SyntaxScope05', 'unbalanced quoted delimiters are rejected in the declaration',
            'syntax pair { "(" x=expr => x; }\npart 1 = 0', 'syntax', at(1)),
        project('ReturnOption01', 'optional results promote bare explicit and tail values exactly once', `fn maybe(n: Int) -> Option<Int> {
    if n < 0 { return None }
    if n == 0 { return 0 }
    match n { 1 => Some(1); _ => n; }
}
fn delegate(n) -> Option<Int> { maybe(n) }
fn nested() -> Option<Option<Int>> { Some(None) }
let step = { n => if n > 0 { (n mod 10, n div 10) } else { None } }
part 1 = (delegate(-1) == None, maybe(0)!, delegate(1)!, maybe(7)!)
part 2 = nested() == Some(None)
part 3 = 1007.unfold(step).reversed()
fn early(flag) { if flag { return 42 }; None }
part 4 = (early(true)!, early(false) == None)`,
            run(answers(tuple(bool(true),int(0),int(1),int(7)), bool(true), ints(1,0,0,7), tuple(int(42),bool(true))))),
        project('ReturnOption02', 'typed callback result contexts include matches and unpacked calls', `fn use(value: Int, f: fn(Int) -> Option<Int>) { f(value)! }
let identity: fn(Int) -> Option<Int> = { x => x }
part 1 = use(41, { $0 + 1 })
part 2 = use(f: match { 1 => 9; _ => None; }, value: 1)
part 3 = use(..(13, { x => x }))
part 4 = use(..{value: 7, f: { x => x * 3 }})
fn make() -> fn(Int) -> Option<Int> { { x => x + 1 } }
part 5 = identity(8)!
part 6 = make()(9)!`, run(answers(int(42),int(9),int(13),int(21),int(8),int(10)))),
        staticCase('ReturnOption03', 'a mismatched optional payload is rejected',
            'fn f() -> Option<Int> { "no" }\npart 1 = f()', 'type'),
        staticCase('ReturnOption04', 'ordinary parameter passing requires explicit Some',
            'fn f(x:Option<Int>) { x }\npart 1 = f(1)', 'type'),
        project('Fallback01', 'fallback evaluates each selected operand once and keeps its type', `var trace = []
fn mark(n) { trace.push(n); n }
fn choose(x,y) { x ?? y }
part 1 = (mark(0) ?? mark(7) ?? mark(8), trace)
part 2 = -4 ?? fail("skipped")
part 3 = (0 ?? 3 + 4 == 7, (1..1 ?? 2..4).len())
part 4 = (choose([], [0]), [0] ?? [9], "" ?? "ok", "x" ?? fail("skipped"))
let empty: Map<Int,Int> = map()
var other = empty
other[3] = 4
part 5 = ((empty ?? other)[3], (set([]) ?? set([2])).len())
part 6 = 0
    ?? 6 |> { $0 * 2 }`, run(answers(tuple(int(7),ints(0,7)),int(-4),tuple(bool(true),int(2)),
            tuple(ints(0),ints(0),text('ok'),text('x')),tuple(int(4),int(1)),int(12)))),
        project('Fallback02', 'countable witnesses implement fallback for user collections', `type Bag = { size: Int }
var calls = 0
extension fn len(self: Bag) { calls += 1; self.size }
fn choose(x: Countable, y) { x ?? y }
let answer = choose(Bag {size:0}, Bag {size:3})
part 1 = (answer.size, calls)
let a = {len: { () => 0 }, value: 1}
let b = {len: { () => 1 }, value: 2}
part 2 = (a ?? b).value`, run(answers(tuple(int(3),int(1)),int(2)))),
        staticCase('Fallback03', 'fallback operands must have the same type', 'part 1 = 0 ?? [0]', 'type'),
        staticCase('Fallback04', 'boolean values do not supply an emptiness test', 'part 1 = false ?? true', 'type'),
        staticCase('Fallback05', 'checking emptiness preserves effect restrictions', `type Bag = { size: Int }
var calls = 0
extension fn len(self: Bag) { calls += 1; self.size }
let p = pattern { n=int => Bag{size:n} ?? Bag{size:2}; }
part 1 = "1".parse { p }`, 'effect'),
        project('Choose01', 'integer choice selects values using ordinary argument evaluation', `var seen = []
fn mark(n) { seen.push(n); n }
part 1 = (choose(0, "yes", "no"), choose(-1, [2], [3]), choose(5, 7, 8))
part 2 = (choose(mark(0), mark(1), mark(2)), seen)
part 3 = choose(no: 9, condition: 0, yes: 8)
part 4 = (choose(false, { () => mark(4) }, { () => 6 })(), seen)
part 5 = choose(1 == 1, 4, 2)`, run(answers(
            tuple(text('no'), ints(2), int(7)), tuple(int(2), ints(0,1,2)), int(9), tuple(int(6), ints(0,1,2)), int(4)))),
        staticCase('Choose02', 'choice alternatives have the same type', 'part 1 = choose(1, "yes", 0)', 'type'),
        staticCase('Choose03', 'choice conditions must be integers or booleans', 'part 1 = choose("test", 1, 2)', 'type'),
        project('Repeat01', 'repeat tests the round and both states after each single step', `var calls = []
fn step(n) { calls.push(n); n + 2 }
var checks = []
fn stop(i, before, after) { checks.push((i,before,after)); i == 3 }
part 1 = (repeat(1, step, stop: stop), calls, checks)
part 2 = repeat("seed", { _ => "first" }, stop: { (i, _, _) => i == 1 })
part 3 = repeat(set([0]), { $0.union(set([1])) }, stop: { (_, a, b) => a.len() == b.len() }).len()`,
            run(answers(tuple(int(7), ints(1,3,5), list(tuple(int(1),int(1),int(3)),tuple(int(2),int(3),int(5)),tuple(int(3),int(5),int(7)))), text('first'), int(2)))),
        project('Pipe01', 'thread a value through unary functions in order', `fn roll(ds) { ds.fold(0, { 10 * $0 + $1 }) }
fn unroll(n) { n.unfold({ if $0 == 0 { None } else { ($0 mod 10, $0 div 10) } }).reversed() }
fn numeric_op(screen, op) { screen |> roll |> op |> unroll }
let double = { $0 * 2 }
let twice_and_increment = { $0 |> double |> { $0 + 1 } }
part 1 = numeric_op([1,2,3], double)
part 2 = 1 + 3
    |> twice_and_increment
part 3 = (2,3) |> { add(..$0) }
fn add(x, y) { x + y }
var trace = 0
fn source() { trace = trace * 10 + 1; 3 }
fn stage() { trace = trace * 10 + 2; double }
part 4 = (source() |> stage(), trace)
part 5 = double |> { f => f(7) }`,
            run(answers(ints(2,4,6),int(9),int(5),tuple(int(6),int(12)),int(14)))),
        staticCase('Pipe02', 'a pipeline stage must accept the piped value',
            'fn add(x,y) { x+y }\npart 1 = 1 |> add', 'type'),
        project('Unfold01', 'unfold emits list items in order until the first None', `var calls = 0
fn digit(n) { calls += 1; if n == 0 { None } else { Some((n mod 10, n div 10)) } }
let seed = 1007
let digits = seed.unfold(digit)
part 1 = (digits, calls)
part 2 = (unfold(0, digit), calls)
part 3 = unfold(seed, digit).reversed()
part 4 = [3].unfold { state =>
    let n = state[0]
    if n == 0 { None } else { Some((display(n), [n - 1])) }
}`, run(answers(tuple(ints(7,0,0,1),int(5)), tuple(list(),int(6)), ints(1,0,0,7),
            list(text('3'),text('2'),text('1'))))),
        project('Cycled01', 'state transitions are lazy, exclude the stop and stay exhausted', `var steps = 0
let view = cycled(1, next: { n => steps += 1; n * 2 }, stop: { n => n == 8 })
part 1 = (view.take(0), steps)
let a = view.iter()
let b = view.iter()
part 2 = (a()!, a()!, b()!, steps)
part 3 = (a() == None, a() == None, steps)
part 4 = cycled("r", next: { s => "\\(s)o" }).take(2)
part 5 = cycled(0, next: { n => n }, stop: { n => n == 0 }).take(3)`,
            run(answers(tuple(list(),int(0)), tuple(int(2),int(4),int(2),int(3)),
                tuple(bool(true),bool(true),int(4)), list(text('ro'),text('roo')), list()))),
        project('Cycled02', 'iterables reopen lazily and empty laps terminate', `var opens = 0
let source = { iter: { () => opens += 1; [4, 7].iter() } }
let view = source.cycled()
part 1 = (view.take(0), opens)
part 2 = (view.take(5), opens)
var visits = 0
let pull = "🍐é".cycled(stop: { ch => visits += 1; visits == 3 }).iter()
part 3 = (pull()!, pull()!, pull() == None, pull() == None, visits)
let empty: List<Int> = []
part 4 = empty.cycled().take(1)
part 5 = set([7, 3, 7]).cycled().take(3)`,
            run(answers(tuple(list(),int(0)),tuple(ints(4,7,4,7,4),int(3)),
                tuple({Char:'🍐'},{Char:'é'},bool(true),bool(true),int(3)),list(),ints(7,3,7)))),
        project('LibraryAPI01', 'grid dimensions and optional lookup distinguish missing coordinates from empty cells', `let grid = [[None, Some(7)]].grid()
let empty: Grid<Int> = [[],[]].grid()
var visits = 0
fn fallback() { visits += 1; Some(9) }
part 1 = (grid.width(), grid.height(), empty.width(), empty.height())
part 2 = (grid.lookup((0,0)) == Some(None), grid.lookup((2,0)) == None)
part 3 = (grid[(1,0), default: fallback()]!, grid[(5,0), default: fallback()]!, visits)`,
            run(answers(tuple(int(2),int(1),int(0),int(2)), tuple(bool(true),bool(true)), tuple(int(7),int(9),int(1))))),
        project('LibraryAPI02', 'window views pull on demand with independent snapshots and sticky exhaustion', `var pulls = 0
let source = {iter: { () =>
    var index = 0
    { () =>
        pulls += 1
        if index == 4 { return None }
        index += 1
        Some(index)
    }
}}
let view = source.windows_view(2)
part 1 = (view.take(0) == [], pulls)
let pull = view.iter()
let first = pull()!
part 2 = (first, pull()!, pull()!, first)
part 3 = (pull() == None, pull() == None, pulls)
part 4 = (view.take(1), pulls)`,
            run(answers(tuple(bool(true),int(0)), tuple(ints(1,2),ints(2,3),ints(3,4),ints(1,2)),
                tuple(bool(true),bool(true),int(5)), tuple(list(ints(1,2)),int(7))))),
        project('LibraryAPI03', 'option transformations and fallback preserve absence and lazy evaluation', `var visits = 0
let lazy = { () => visits += 1; 9 }
part 1 = Some(3).map { $0+1 }.unwrap_or_else(lazy)
let empty: Option<Int> = None
part 2 = (empty.and_then { Some($0+2) }.unwrap_or(0), visits)
part 3 = (empty.unwrap_or_else(lazy), visits)
part 4 = Some(3).and_then { Some($0+2) }!`, run(answers(int(4),tuple(int(0),int(0)),tuple(int(9),int(1)),int(5)))),
        project('LibraryAPI04', 'text helpers operate on scalars and retain empty split fields', `part 1 = " \\t🎵hello\\n ".trim()
part 2 = ("🎵hello".starts_with("🎵"), "🎵hello".starts_with("h"), "".starts_with(""), "say🎵".ends_with("🎵"), "a".ends_with("long"))
part 3 = "|a||🎵|".split_on('|')
part 4 = "   ".trim()`, run(answers(text('🎵hello'),tuple(bool(true),bool(false),bool(true),bool(true),bool(false)),
            list(text(''),text('a'),text(''),text('🎵'),text('')),text('')))),
        project('LibraryAPI05', 'Dijkstra best path uses stable goal and predecessor order', `let routes = dijkstra(0, { n =>
    match n { 0 => [edge(1, cost: 1), edge(2, cost: 1)]; _ => []; }
}, goal: { $0 > 0 })
part 1 = (routes.best_cost(), routes.best_goals(), routes.best_path())`,
            run(answers(tuple(int(1),ints(1,2),ints(0,1))))),
        {
            id:'LibraryAPI06', title:'documented graph domain imports work without the prelude',
            library:{...await readLibrary(), 'std/prelude.rl':''},
            files:{'main.rl':`import { digraph, neighbors } from "std/graph/graph.rl"
import { bfs, distance_to } from "std/graph/bfs.rl"
import { unwrap } from "std/core/option.rl"
let routes = digraph { "oak" -> "elm"; "elm" -> "ash"; }
part 1 = bfs("oak", routes.neighbors).distance_to("ash")!`},
            runs:[run(answers(int(2)))],
        },
        project('LibraryAPI07', 'result operations retain recoverable errors', `let original: Result<Int, Text> = Ok(2)
let invalid: Result<Int, Text> = Err("bad")
part 1 = original.map { $0+1 }.and_then { Ok($0*2) } == Ok(6)
part 2 = invalid.map { $0+1 }.map_error { $0.starts_with("b") } == Err(true)`,
            run(answers(bool(true),bool(true)))),
        project('Invariant01', 'function joins retain the normally returning result in either branch order', `let a = if false { fail } else { { x => 42 } }
let b = if true { { x => 43 } } else { fail }
part 1 = (a("x"), b("x"))`, run(answers(tuple(int(42),int(43))))),
        staticCase('Invariant02', 'a branch join cannot inhabit Bool with Int', `let f = if false { fail } else { { x => 42 } }
let x: Bool = f("x")
part 1 = x`, 'type', at(2)),
        staticCase('Invariant03', 'a mutable function cannot widen its invariant return slot', `var f = fail
f = { x => 42 }
part 1 = f("x")`, 'type', at(2)),
        project('Invariant04', 'forward local function references use the declared lexical capture', `let x = 1
fn outer() {
    let h = f
    let x = true
    fn f() { x }
    h()
}
part 1 = outer()`, run(answers(bool(true)))),
        staticCase('Invariant05', 'a forward reference cannot type a shadowed Bool capture as Int', `let x = 1
fn outer() {
    let h = f
    let x = true
    fn f() { x }
    h()
}
let y: Int = outer()
part 1 = y`, 'type', at(8)),
        staticCase('Invariant06', 'a forwarded requirement preserves access at the inner use', `import { Reader, inspect } from "util.rl"
type Box = opaque { read: fn(Int) -> Int }
fn relay(x: Reader) { inspect(x) }
part 1 = relay(Box { read: { x => x + 1 } })`, 'type', {}, {
            'util.rl': `export concept Reader { read(Int) -> Int }
export fn inspect(x: Reader) { x.read(1) }`,
        }),
        staticCase('Invariant07', 'an inner private field cannot substitute for an Int witness', `import { Reader, inspect, Box, box } from "util.rl"
fn relay(x: Reader) { inspect(x) }
let y: Int = relay(box())
part 1 = (box().read(1), y)`, 'type', {}, {
            'util.rl': `export type Box = opaque { read: fn(Int) -> Bool }
export fn box() { Box { read: { x => true } } }
export extension fn read(self: Box, x: Int) { 42 }
export concept Reader { read(Int) -> Int }
export fn inspect(x: Reader) { x.read(1) }`,
        }),
        project('Invariant08', 'contextual sum preserves an inner ordinary call',
            'part 1 = sum sum(xs) for xs in [[1,2],[3,4]]', run(answers(int(10)))),
        project('Invariant09', 'ordinary parenthesized calls keep their trailing closures when a form does not match', `syntax choose [expr] { arms=match_arms => arms; }
fn choose(x: Int, f: fn(Int) -> Int) { f(x) }
part 1 = choose(2) { $0 + 1 }`, run(answers(int(3)))),
        await example('C01/C14/C17', 'depths',
            run(answers(int(0), int(0)), {'depths.txt': '7\r\n'}),
            run(answers(int(3), int(1)), {'depths.txt': '1\n2\n3\n4\n'})),
        await example('C02/C17', 'assembly'),
        await example('C03/C17', 'maze'),
        await example('Docs01', 'beacon-tape',
            run(answers(int(24), int(2)), {'tape.txt': 'pulse(-4)quiet()#pulse(22)listen()pulse(+6)'})),
        await example('Docs02', 'paper-folds',
            run(answers(int(1), int(1)), {'sheet.txt': '1,0\n3,0\nfold x=2\n'}),
            run(errRun('requirement'), {'sheet.txt': '1,0\nfold z=2\n'})),
        await example('Docs03', 'signal-marker',
            run(answers(int(4), int(7)), {'signal.txt': 'abcdefg\n'}),
            run(errRun('requirement'), {'signal.txt': 'aaaaaaa\n'})),
        await example('Docs04', 'tide-crossing',
            run(answers(int(4), int(4)), {'causeway.txt': '..~..\n'})),
        await example('Docs05', 'dial-rotations',
            run(answers(int(0), int(0)), input('')),
            run(answers(int(4), int(22)), input('L50\nL1000\nR1000\nL1\nR1\n')),
            run(answers(int(2), int(2)), input('R50\r\nL0\r\nR101\r\n'))),
        await example('Docs06', 'metered-billing',
            run(answers(int(272), int(112)), {'meters.txt': '0\n10\n30\n31\n'}),
            run(errRun('requirement'), {'meters.txt': '-1\n'})),
        await example('Docs07', 'packet-stream',
            run(answers(int(8), int(8)), {'packets.txt': '0x7\n2x4\n'}),
            run(errRun('requirement'), {'packets.txt': '-1x3\n'})),
        project('Mod01', 'word remainder shares floor arithmetic and product precedence', `part 1 = (-1 mod 5, 1 mod -5, -1 mod -5)
part 2 = 2 + 17 mod 5 * 3
part 3 = 29 mod 10 div 2
part 4 = 123456789012345678901234567890 mod 97 == 123456789012345678901234567890 % 97`,
            run(answers(tuple(int(4),int(-4),int(-1)),int(8),int(4),bool(true)))),
        project('Mod02', 'word remainder rejects zero divisors', 'part 1 = 17 mod 0', run(errRun('arithmetic', at(1)))),
        project('C04', 'floor division and exact integers', `part 1 = 9223372036854775807 + 1
part 2 = -1 div 5
part 3 = -1 % 5
part 4 = 1 div -5
part 5 = 1 % -5
part 6 = 123456789012345678901234567890 * 98765432109876543210`, run(answers(
            int('9223372036854775808'), int(-1), int(4), int(-1), int(-4),
            int(123456789012345678901234567890n * 98765432109876543210n)))),
        project('C05', 'whole point grammar and error suffixes', `let point = pattern { x=int "," y=int; }
part 1 = #resource("input.txt").parse { point }`,
            run(answers(record({x: int(1), y: int(2)})), input('01,2')),
            run(errRun('parse', at(2), inputAt([1,2], [1,3])), input('1.2oops')),
            run(errRun('parse', at(2), inputAt([1,4], [1,8])), input('1,2oops'))),
        project('C06', 'ordered exhaustive match', `let point = pattern { int "," int; }
let value = #resource("input.txt").parse { point }
part 1 = match value {
    (0, _) => 1;
    (_, 0) => 2;
    _ => 3;
}`, run(answers(int(1)), input('0,0')), run(answers(int(2)), input('3,0')),
            run(answers(int(3)), input('1,2'))),
        staticCase('C07', 'transitive pattern effects', `var calls = 0
fn tick(n: Int) { calls += 1; n }
let read = match { n => tick(n); }
part 1 = match 4 { read(n) => n; }`, 'effect'),
        staticCase('C08', 'nominal record equality', `type Point = { x: Int, y: Int }
part 1 = Point { x: 1, y: 2 } == { y: 2, x: 1 }`, 'type', at(2)),
        project('C08', 'structural record equality', 'part 1 = { x: 1, y: 2 } == { y: 2, x: 1 }', run(answers(bool(true)))),
        project('C09/C10', 'nested generic, snapshots and captured binding', `type Box<T> = { item: T }
let inside = [[3]].grid()
let original: Box<Grid<Grid<Int>>> = Box { item: [[inside]].grid() }
var copy = original
copy.item[(0,0)][(0,0)] = 8
var value = 1
let current = { () => value }
value = 7
part 1 = original.item[(0,0)][(0,0)]
part 2 = copy.item[(0,0)][(0,0)]
part 3 = current()`, run(answers(int(3), int(8), int(7)))),
        staticCase('C09', 'unary type constructor rejects two arguments', `type Box<T> = { item: T }
let x: Box<Int,Text> = Box { item: 1 }`, 'type', at(2)),
        project('C11', 'missing dictionary key', `let d: Map<Text,Int> = {}
part 1 = 42
part 2 = d["absent"]`, run(errRun('key', at(3)))),
        project('C11/C12', 'lazy defaults and insertion', `var d: Map<Text,Int> = {}
part 1 = d["a", default: 9]
part 2 = d.len()
d["a", default: 0] += 3
part 3 = d["a", default: fail("unexpected evaluation")]
part 4 = d.len()`, run(answers(int(9), int(0), int(3), int(1)))),
        {
            id: 'C13', title: 'diamond imports share one module instance',
            files: {
                'main.rl': 'import { left } from "./left.rl"\nimport { right } from "./right.rl"\npart 1 = left()\npart 2 = right()',
                'left.rl': 'import { next } from "./shared.rl"\nexport let left = next',
                'right.rl': 'import { next } from "./shared.rl"\nexport let right = next',
                'shared.rl': 'var i = 0\nexport fn next() { i += 1; i }',
            }, runs: [run(answers(int(1), int(2)))],
        },
        staticCase('C13', 'cycle checked before execution',
            'import { b } from "./b.rl"\nexport let a = 1\npart 1 = fail("must not execute")', 'module', undefined,
            {'b.rl': 'import { a } from "./main.rl"\nexport let b = a'}),
        staticCase('C13', 'missing dependency',
            'import { x } from "./absent.rl"\npart 1 = x', 'module'),
        project('C15', 'scalar columns after CRLF and a non-BMP character', `let prefixed = pattern { "🙂" int; }
part 1 = #resource("input.txt").parse { lines { prefixed } }`,
            run(answers(list(int(2), int(8))), input('🙂2\r\n🙂8\r\n')),
            run(errRun('parse', at(2), inputAt([2,2], [2,3])), input('🙂2\r\n🙂x'))),
        project('C16', 'whole selection versus committed prefix', `let ab = pattern { "a" => 1; "ab" => 2; }
part 1 = "ab".parse { (ab) }
part 2 = match #resource("input.txt") { s => s.parse { ab "!" }; }`,
            run(answers(int(2), int(1)), input('a!')),
            run(errRun('parse', at(3), inputAt([1,2], [1,3])), input('ab!'))),
        project('E01', 'grammar scanning and final newline', `part 1 = "a+01b-3c02".scan { int }
part 2 = "1\\r\\n2\\r\\n".parse { lines { int } }
part 3 = "".parse { lines { int } }`, run(answers(list(int(1), int(-3), int(2)), list(int(1), int(2)), list()))),
        project('E02', 'section, words and sep combinators', `part 1 = "\\n1  2\\n3\\n\\n\\n4 5\\n".parse { sections { lines { words { int } } } }
part 2 = #resource("input.txt").parse { sep(",") { int } }`,
            run(answers(list(list(list(int(1),int(2)), list(int(3))), list(list(int(4),int(5)))), list(int(1),int(2))), input('1,2')),
            run(errRun('parse', at(2), inputAt([1,3],[1,3])), input('1,'))),
        project('E03', 'no-progress grammar fails at runtime', 'part 1 = "x".scan { "" }', run(errRun('grammar', at(1)))),
        project('E04', 'source-level BFS, directed graph and FIFO tie order', `let g = digraph { "a" -> "b"; "a" -> "c"; "a" -> "b"; "b" -> "d"; "c" -> "d"; "x"; }
let paths = bfs("a", g.neighbors)
part 1 = paths.distance_to("d")!
part 2 = paths.path_to("d")!
part 3 = g.neighbors("x")
part 4 = paths.distance_to("x") == None`, run(answers(int(2),list(text('a'),text('b'),text('d')),list(),bool(true)))),
        project('E05', 'read-only callbacks and deterministic short circuit', `let bad = { x => fail("short circuit") }
part 1 = true or bad(0)
part 2 = false and bad(0)
part 3 = any x in [0,1] where x == 0 or bad(x)
part 4 = all x in [0,1] where x != 0 and bad(x)`, run(answers(bool(true),bool(false),bool(true),bool(false)))),
        project('E06', 'operand evaluation order and compound place evaluated once', `var calls = 0
fn key() { calls += 1; "x" }
var d: Map<Text,Int> = {}
d[key(), default: 7] += 5
part 1 = d["x"]
part 2 = calls`, run(answers(int(12),int(1)))),
        project('E07', 'immutable syntactic functions generalize across calls', `let id = { x => x }
part 1 = (id(4), id("four"))`, run(answers(tuple(int(4),text('four'))))),
        staticCase('E08', 'unconstrained empty collection', 'let empty = []', 'type'),
        staticCase('E09', 'comparison chain', 'part 1 = 0 < 1 < 2', 'syntax', at(1)),
        staticCase('E10', 'mandatory match clause terminator', 'part 1 = match 1 { n => n }', 'syntax', at(1)),
        staticCase('E11', 'mandatory grammar clause terminator', 'let g = pattern { int }', 'syntax', at(1)),
        staticCase('E12', 'immutable root of nested place', 'let xs = [[1]]\nxs[0][0] = 0', 'type', at(2)),
        staticCase('E13', 'unprintable part', 'part 1 = { x => x }', 'type'),
        project('E14', 'negative bounds fail without retaining earlier parts', `part 1 = 2
part 2 = "🙂x"[-1]`, run(errRun('bounds', at(2)))),
        project('E15', 'divisor zero', 'part 1 = 17 div 0', run(errRun('arithmetic', at(1)))),
        project('E16', 'resources loaded only when reached', `let yes = #resource("input.txt") == "yes"
part 1 = if yes { #resource("missing.txt") } else { "ok" }`,
            run(answers(text('ok')), input('no')), run(errRun('resource', at(2)), input('yes'))),
        {
            id: 'E17', title: 'resources relative to an imported module',
            files: {'main.rl': 'import { value } from "./lib/a.rl"\npart 1 = value',
                'lib/a.rl': 'export let value = #resource("./data.txt").parse { int }'},
            runs: [
                run(answers(int(5)), {'lib/data.txt':'05', 'data.txt':'-99'}),
                run(errRun('parse', at(1, 'lib/a.rl'), {path:'lib/data.txt', start:[1,3], end:[1,5]}),
                    {'lib/data.txt':'05💡?', 'data.txt':'5'}),
            ],
        },
        staticCase('E18', 'unknown import', 'import { missing } from "./a.rl"', 'module', undefined, {'a.rl':'export let x = 1'}),
        staticCase('E19', 'parts permitted only in entry', 'import { x } from "./a.rl"', 'module', undefined, {'a.rl':'export let x = 1\npart 1 = x'}),
        staticCase('E20', 'type checking covers dead branches', 'part 1 = if true { 7 } else { missing }', 'type', at(1)),
        project('E21', 'resource-independent input values and canonical part labels', `part 009 = 0001_002
part 3 = '🙂'`, run({parts: [{label:'9',value:int(1002)},{label:'3',value:{Char:'🙂'}}]})),
        project('E22', 'zero-cost graph edge fails', `let moves = { n => [edge(n + 1, cost: 0)] }
let result = dijkstra(0, moves, goal: { n => n == 1 })
part 1 = result.cost`, run(errRun('requirement'))),
        project('E23', 'projects can define lexical extensions on primitive receivers', 'extension fn add_one(self: Int) { self + 1 }\npart 1=41.add_one()', run(answers(int(42)))),
        project('E24', 'all portable result encodings', `type Point = { x: Int }
type Choice = Nothing | Item(Text)
var m: Map<Text, Int> = {}
m["b"] = 3
m["a"] = 4
m["b"] = 1
part 1 = ()
part 2 = set([2,1,2])
part 3 = m
part 4 = [[1,2]].grid()
part 5 = Point { x: 3 }
part 6 = Item("ok")
part 7 = 1..3`, run(answers(
            {Unit:null}, {List:[int(2),int(1)]}, {Map:[[text('b'),int(1)],[text('a'),int(4)]]},
            list(ints(1,2)), {Record:{type:'main.rl::Point',fields:{x:int(3)}}},
            {Variant:{type:'main.rl::Choice',tag:'Item',args:[text('ok')]}},record({start:int(1),end:int(3)})))),
        {
            id: 'E25', title: 'caller-supplied multi-file library source',
            files: {'main.rl':'part 1 = 20.double()'},
            library: {
                'std/prelude.rl':'import { multiplier } from "./numbers.rl"\nexport extension fn double(self: Int) { self * multiplier }',
                'std/numbers.rl':'export let multiplier = 2',
            }, runs:[run(answers(int(40)))],
        },
        {
            id: 'Modules01', title: 're-exports preserve nominal identity through multiple modules',
            files: {
                'main.rl': 'import { Choice } from "./api.rl"\npart 1 = Chosen(8)',
                'api.rl': 'export import { Choice } from "./middle.rl"',
                'middle.rl': 'export import { Choice } from "./choice.rl"',
                'choice.rl': 'export type Choice = Chosen(Int) | Empty',
            }, runs: [run(answers({Variant: {type: 'choice.rl::Choice', tag: 'Chosen', args: [int(8)]}}))],
        },
        staticCase('Modules02', 'ordinary imports stay private beside re-exports',
            'import { secret } from "./api.rl"', 'module', at(1), {
                'api.rl': 'import { secret } from "./values.rl"\nexport import { visible } from "./values.rl"',
                'values.rl': 'export let secret = 3\nexport let visible = 4',
            }),
        {
            id: 'Methods01', title: 'type imports carry public methods through re-exports',
            files: {
                'lib/batch.rl': `export type Batch<T> = { values: List<T> }
extension fn storage(self: Batch<_>) { self.values }
export extension fn head(self: Batch<_>) { self.storage()[0] }
export extension fn add(self: Batch<_>, value) { self.head() + value }`,
                'api.rl': 'export import { Batch } from "./lib/batch.rl"',
                'main.rl': `import { Batch } from "./api.rl"
type Score = Points(Int)
extension fn head(self: Score) { match self { Points(n) => n; } }
let batch = Batch { values: [4, 7] }
let head = batch.head
part 1 = (head(), Points(9).head(), batch.add(3))
part 2 = Batch { values: ["ok"] }.head()
part 3 = ({wrapped: [batch]}).wrapped[0].head()`,
            }, runs: [run(answers(tuple(int(4), int(9), int(7)), text('ok'), int(4)))],
        },
        staticCase('Methods02', 'private receiver methods stay local',
            'import { Box } from "./types.rl"\npart 1 = Box{n:3}.secret()', 'type', at(2), {
                'types.rl': 'export type Box = { n:Int }\nlocal extension fn secret(self: Box) { self.n }',
            }),
        {
            id:'Methods03', title:'an imported receiver can have a lexical extension family',
            files:{
                'types.rl':'export type Box = { n:Int }',
                'extra.rl':'import { Box } from "./types.rl"\nexport extension fn size(self: Box, by: Int) { self.n * by }\nexport extension fn size(self: Box) { self.size(by:2) }',
                'main.rl':'import { Box } from "./types.rl"\nimport { size } from "./extra.rl"\nlet b=Box{n:3}\npart 1=(b.size(),b.size(by:3))',
            },runs:[run(answers(tuple(int(6),int(9))))],
        },
        staticCase('Methods03b', 'a lexical extension stays in its import scope',
            'import { Box } from "./types.rl"\nimport { use } from "./extra.rl"\npart 1=Box{n:1}.size()', 'type', at(3),
            {'types.rl':'export type Box={n:Int}','extra.rl':'import { Box } from "./types.rl"\nexport extension fn size(self:Box){self.n}\nexport fn use(b:Box){b.size()}'}),
        staticCase('Methods04', 'a project receiver cannot call storage primitives',
            'type Box = { xs: List<Int> }\nextension fn size(self: Box) { __len(self.xs) }', 'type', at(2)),
        staticCase('Methods05', 'duplicate method on the same type is an error',
            'type Box = { n:Int }\nextension fn size(self: Box){self.n}\nextension fn size(self: Box){0}', 'type', at(3)),
        project('Methods06', 'same-module receiver types and field precedence',
            `type A = { x: Int }
type B = { x: Int }
type C = { size: fn(Int) -> Int }
extension fn size(self: A) { self.x }
extension fn size(self: B, times) { self.x * times }
extension fn size(self: C) { 0 }
part 1 = (A{x:2}.size(), B{x:3}.size(times: 4), C{size: { x => x + 1 }}.size(4))`,
            run(answers(tuple(int(2), int(12), int(5))))),
        project('Syntax01', 'local clauses, ordered captures and immediate use', `var calls = 0
fn next() { calls += 1
    calls }
syntax pair {
    "reverse" a=expr "," b=expr => (b, a);
    x=ident => (x, x);
}
let value = 7
part 1 = pair { reverse next(), next() }
part 2 = pair { value }
part 3 = calls`, run(answers(tuple(int(2), int(1)), tuple(int(7), int(7)), int(2)))),
        {
            id: 'Syntax02', title: 'imported projections keep their helpers and caller bindings',
            files: {
                'lib/forms.rl': `fn adjust(x) { x + 1 }
export syntax shifted { x=expr => adjust(x); }`,
                'api.rl': 'export import { shifted } from "./lib/forms.rl"',
                'main.rl': `import { shifted } from "./api.rl"
fn adjust(x) { x * 10 }
part 1 = shifted { adjust(3) }`,
            }, runs: [run(answers(int(31)))],
        },
        project('Syntax03', 'library partial match captures and skips mismatches', `let point = pattern { x=int "," y=int; }
let x = 90
let f = matching { point(p) => p.x + x }
part 1 = ["3,5", "noise", "8,1"].filter_map(f)
part 2 = [None, Some(5)].filter_map(matching { Some(x) => x + 1 })`,
            run(answers(ints(93,98), ints(6)))),
        project('Syntax04', 'arm projection failures preserve caller line', `let f = matching { Some(n) => 1 div n }
part 1 = [None, Some(0)].filter_map(f)`, run(errRun('arithmetic', at(1)))),
        staticCase('Syntax05', 'syntax capture diagnostics identify the caller',
            'syntax keep { x=expr => x; }\npart 1 = keep { missing }', 'type', at(2)),
        staticCase('Syntax06', 'syntax rejects ambiguous literal prefixes',
            'syntax dup { "by" a=expr => a;\n "by" b=ident => b; }', 'syntax', at(2)),
        staticCase('Syntax07', 'a private form cannot be imported',
            'import { keep } from "./forms.rl"', 'module', at(1),
            {'forms.rl': 'local syntax keep { x=expr => x; }'}),
        staticCase('Syntax08', 'unknown clause keyword is diagnosed at the invocation',
            'syntax pick { "from" x=expr => x; }\npart 1 = pick { other 2 }', 'syntax', at(2)),
        project('Syntax09', 'grammar separators bound expressions outside nested delimiters',
            `syntax ends { a=expr ".." b=expr => (a, b); }
part 1 = ends { (1..4).len() .. ends { 2 .. 3 } }`,
            run(answers(tuple(int(3), tuple(int(2), int(3)))))),
        project('Sets01', 'source set construction preserves first encounter across element types',
            `let numbers = set([2, 9, 2, 3])
let letters = "baba".to_set()
part 1 = collect { for n in numbers { yield n } }
part 2 = collect { for c in letters { yield c } }`,
            run(answers(ints(2,9,3), list({Char:'b'}, {Char:'a'})))),
        project('Bounds01', 'one constrained body accepts native storage and type-owned methods',
            `type Batch<T> = { values: List<T> }
extension fn len(self: Batch<_>) { self.values.len() }
fn twice(xs: Countable) { let get = xs.len
    get() + get() }
let f = twice
part 1 = (twice([1,2,3]), f("🙂α"), twice(Batch{values:[7]}))`,
            run(answers(tuple(int(6), int(4), int(2))))),
        {
            id:'Bounds02', title:'imported composed concepts and associated result types',
            files:{
                'api.rl': `export concept Read<T> { read(at: Int) -> T }
export concept SizedRead<T> { Countable; Read<T> }
export fn first(xs: SizedRead<_>) { xs.read(at: 0) }`,
                'main.rl': `import { SizedRead, first } from "./api.rl"
type Sample<T> = { values: List<T> }
export extension fn read(self: Sample<_>, at: Int) { self.values[at] }
export extension fn len(self: Sample<_>) { self.values.len() }
fn forward(xs: SizedRead<_>) { first(xs) }
part 1 = forward(Sample{values:["abc"]})
part 2 = forward(Sample{values:[8]})`,
            }, runs:[run(answers(text('abc'), int(8)))],
        },
        staticCase('Bounds03', 'body can use only promised receiver operations',
            'fn invalid(xs: Countable) { xs[0] }', 'type', at(1)),
        staticCase('Bounds04', 'body cannot silently specialize an abstract parameter',
            'fn invalid(xs: Countable) { xs * 2 }', 'type', at(1)),
        staticCase('Bounds05', 'unused bounds still require an implementation',
            'concept Read { read() -> Int }\nfn ignore(x: Read) { 0 }\npart 1 = ignore(2)', 'type', at(3)),
        staticCase('Bounds06', 'a witness has to return the declared type',
            'type Box = { n:Int }\nextension fn len(self: Box){false}\nfn use(x: Countable) {x.len()}\npart 1 = use(Box{n:1})', 'type', at(4)),
        staticCase('Bounds07', 'concept evidence checks external argument labels',
            'concept Read { read(at: Int) -> Int }\ntype Box = { n:Int }\nextension fn read(self: Box, n){n}\nfn f(x: Read){x.read(at: 0)}\npart 1 = f(Box{n:1})', 'type', at(5)),
        project('Resolution01', 'structural witnesses select more than one shape of an overload family', `concept Sorted {
    sort() -> List<Int>
    sort(first: Int) -> List<Int>
}
fn ordered(xs: Sorted) { (xs.sort(), xs.sort(first: 2)) }
fn counts(x) { (x.most_common(), x.most_common(1), x.least_common()) }
fn positions(x) { (x.enumerate(), x.enumerate { n => n == 2 }) }
part 1 = ordered([3,1,2])
part 2 = counts(counter([1,2,1]))
part 3 = positions([[1,2]].grid())`,
            run(answers(tuple(ints(1,2,3), ints(1,2)),
                tuple(intPairs([1,2],[2,1]), intPairs([1,2]), intPairs([2,1],[1,2])),
                tuple(list(tuple(tuple(int(0),int(0)),int(1)), tuple(tuple(int(1),int(0)),int(2))),
                      list(tuple(tuple(int(1),int(0)),int(2))))))),
        project('Resolution02', 'witness binding reorders arguments after evaluation and supplies stored defaults', `type Number = {base:Int}
extension fn calculate(self: Number, a: Int, b: Int = 3) { self.base + a * 10 + b }
var calls = 0
fn next() { calls += 1; calls }
fn use(value) { (value.calculate(b: next(), a: next()), value.calculate(1)) }
part 1 = use(Number {base:100})
part 2 = calls`, run(answers(tuple(int(121),int(113)), int(2)))),
        project('Resolution03', 'record unpacking selects a reduced form and evaluates ignored fields', `var calls = 0
fn next() { calls += 1; calls }
let options = {first: 2, ignored: next()}
part 1 = [3,1,2].sort(..options)
part 2 = calls
part 3 = [3,1,2].sort(..({ -$0 }, 2))`,
            run(answers(ints(1,2), int(1), ints(3,2)))),
        project('Resolution04', 'witness effect analysis follows reordered callbacks',
            callWitnessInPattern('clean', 'dirty'), run(answers(int(3), int(0)))),
        staticCase('Resolution05', 'reordering through a witness cannot mask an effectful callback',
            callWitnessInPattern('dirty', 'clean'), 'effect', at(7)),
        project('Bounds08', 'native comparison and key concepts compose on one receiver',
            `concept RankedKey { Comparable; Hashable }
fn record_min(a: RankedKey, b) {
    var table = map()
    table[a] = b
    if a < table[a] { a } else { b }
}
part 1 = record_min(3, 9)
part 2 = record_min("z", "a")
part 3 = record_min('δ', 'β')`, run(answers(int(3), text('a'), {Char:'β'}))),
        staticCase('Bounds09', 'Bool does not satisfy scalar ordering',
            'fn identity(a: Comparable) {a}\npart 1 = identity(true)', 'type', at(2)),
        staticCase('Bounds10', 'lists cannot satisfy a hash-key concept',
            'fn ignore(a: Hashable) {true}\npart 1 = ignore([1])', 'type', at(2)),
        staticCase('Bounds11', 'equality alone cannot justify ordering the receiver',
            'concept Equal { self == self }\nfn bad(x: Equal) {x < x}', 'type', at(2)),
        project('Bounds12', 'a callable record field takes precedence as evidence',
            'fn size(xs: Countable) { xs.len() }\npart 1 = size({len: { () => 4 }})', run(answers(int(4)))),
        {
            id: 'Bounds13', title: 'a fallback cannot supply its own structural evidence',
            library: {'std/prelude.rl': `export concept Needs { probe() -> Int }
export extension fn probe(self: Needs) { 1 }`},
            files: {'main.rl': 'fn f(v: Needs) { v.probe() }\npart 1 = f(3)'},
            invalid: err('compile', 'type', at(2)),
        },
        {
            id: 'Iter01', title:'one user operation supplies traversal, map, fold and queries',
            files: {
                'batch.rl':`export type Batch<T> = { values: List<T> }
export extension fn iter(self: Batch<_>) { self.values.iter() }`,
                'main.rl':`import { Batch } from "./batch.rl"
let xs = Batch{values:[3,1,5]}
fn total(values: Iterable<Int>) { sum n for n in values }
part 1 = xs.map({ n => n * 2 })
part 2 = xs.fold(0, { (acc,n) => acc * 10 + n })
part 3 = total(xs)
part 4 = collect { for case Some(x) in Batch{values:[None, Some(4)]} { yield x } }`
            }, runs:[run(answers(ints(6,2,10),int(315),int(9),ints(4)))],
        },
        project('Iter02', 'cursor snapshots and exhaustion on built-in storage', `var xs = [3,7]
let next = xs.iter()
xs.push(9)
part 1 = (next()!, next()!, next() == None, next() == None)
let ch = "🙂β".iter()
part 2 = (ch()!, ch()!)
let big = (0..999999999999999999999999999).iter()
part 3 = (big()!, big()!)
var m = map()
m["a"] = 3
let pairs = m.iter()
part 4 = pairs()!`,
            run(answers(tuple(int(3),int(7),bool(true),bool(true)), tuple({Char:'🙂'},{Char:'β'}), tuple(int(0),int(1)), tuple(text('a'),int(3))))),
        project('Iter03', 'an unsized tree traversal produces only demanded leaves', `type Tree<T> = Leaf(T) | Branch(Tree<T>,Tree<T>)
var pulls = 0
extension fn iter(self: Tree<_>) {
    var stack = [self]
    { () =>
        pulls += 1
        while stack.len() > 0 {
            match stack.pop_last() {
                Leaf(x) => { return Some(x) };
                Branch(a,b) => { stack.push(b)
                    stack.push(a) };
            }
        }
        None
    }
}
let tree = Branch(Leaf(1), Branch(Leaf(3), Leaf(2)))
part 1 = any x in tree where x == 1
part 2 = pulls
part 3 = collect { for x in tree { yield x } }`,
            run(answers(bool(true),int(1),ints(1,3,2)))),
        staticCase('Iter04', 'iteration-only functions cannot assume a length',
            'fn bad(xs: Iterable<_>) { xs.len() }', 'type', at(1)),
        staticCase('Iter05', 'a traversal must return an option-producing cursor',
            'type Box = { n:Int }\nextension fn iter(self: Box) { { () => self.n } }\npart 1 = collect { for x in Box{n:1} { yield x } }', 'type', at(3)),
        project('Bounds14', 'lambda bounds and read-only method evidence', `fn size(xs: Countable) { xs.len() }
let g = pattern { n=int => size([n]); }
let f = { (xs: Countable) => xs.len() }
part 1 = ("2".parse { g }, f("β"))`, run(answers(tuple(int(1),int(1))))),
        staticCase('Bounds15', 'read-only projections check concrete method effects',
            'type Box = { n:Int }\nvar changes=0\nextension fn len(self: Box) { changes += 1\nself.n }\nfn size(xs: Countable){xs.len()}\nlet p=pattern { n=int => size(Box{n:n}); }\npart 1="4".parse { p }', 'effect'),
        project('Iter06', 'unsized collections support full sorting, bounded sorting and rolling windows',
            `type Batch<T> = { values: List<T> }
extension fn iter(self: Batch<_>) { self.values.iter() }
let xs = Batch{values:[3,1,4,2]}
part 1 = xs.sort()
part 2 = xs.sort(key: { x => -x }, first: 2)
part 3 = xs.windows(2)
part 4 = xs.windows(6)
part 5 = xs.zip("ab")
part 6 = xs.adjacent_pairs()
part 7 = sum(xs)
part 8 = xs.filter({ x => x > 2 })
part 9 = counter(xs)[3]`, run(answers(ints(1,2,3,4),ints(4,3),list(ints(3,1),ints(1,4),ints(4,2)),list(),
                list(tuple(int(3),{Char:'a'}),tuple(int(1),{Char:'b'})),intPairs([3,1],[1,4],[4,2]),int(10),ints(3,4),int(1)))),
        project('Iter07', 'zip advances left first and stops at the first exhausted cursor',
            `type Stream = { side:Int, n:Int }
var trace = 0
extension fn iter(self: Stream) {
    let next = (0..self.n).iter()
    { () => trace = trace * 10 + self.side
        next() }
}
part 1 = Stream{side:1,n:1}.zip(Stream{side:2,n:3})
part 2 = trace
trace = 0
part 3 = Stream{side:1,n:3}.zip(Stream{side:2,n:1})
part 4 = trace`, run(answers(intPairs([0,0]),int(121),intPairs([0,0]),int(1212)))),
        project('Bounds16', 'unannotated generic calls infer custom methods and prefer owned witnesses',
            `type Box = { n:Int }
extension fn read(self: Box, at: Int) { self.n + at }
extension fn len(self: Box) { self.n }
fn get(xs) { xs.read(at: 2) }
fn size(xs) { xs.len() }
part 1 = (get(Box{n:7}), size(Box{n:4}), size([1,2,3]))`,
            run(answers(tuple(int(9),int(4),int(3))))),
        {
            id: 'Index01', title: 'structural subscripts preserve keys, lazy fallback and distinct membership',
            files:{
                'lib.rl': `export type Slots = { cells: Map<Text,Int> }
export extension fn at(self: Slots, k: Text) { self.cells[k, default: -1] }
export extension fn lookup(self: Slots, k: Text) {
    if k in self.cells { Some(self.cells[k]) } else { None }
}
export extension fn contains(self: Slots, k: Text) { k in self.cells }
export extension fn updated(self: Slots, k: Text, v: Int) {
    var cells = self.cells
    cells[k] = v
    Slots{cells:cells}
}`,
                'main.rl': `import { Slots } from "./lib.rl"
concept OptionalRead<K,V> { lookup(K) -> Option<V> }
fn get(xs: Indexable<Text,Int>, k) { xs[k] }
fn otherwise(xs: OptionalRead<Text,Int>, k) { xs[k, default: 7] }
var seen = 0
fn fallback() { seen += 1
    5 }
var xs = Slots{cells:{}}
xs["a"] = 2
part 1 = (get(xs,"a"), get(xs,"z"), otherwise(xs,"z"), "z" in xs)
xs["a", default: fallback()] += 3
xs["b", default: fallback()] += 1
part 2 = (get(xs,"a"), xs["b"], seen, "b" in xs)
`,
            },runs:[run(answers(tuple(int(2),int(-1),int(7),bool(false)),tuple(int(5),int(6),int(1),bool(true))))],
        },
        project('UserTerms01', 'a project defines a delimited term over the shared bounded tokenizer',
            String.raw`import { words_by } from "std/patterns/tokens.rl"
syntax cells { rule=text_pattern => words_by(",🦀", rule); }
part 1 = "1,🦀2,,3\r\n,4🦀5,".parse { lines { cells { int } } }`,
            run(answers(list(ints(1,2,3),ints(4,5))))),
        project('UserTerms02', 'a nested projection can invoke an explicitly read-only callback',
            `fn transform(f: readonly fn(Int) -> Int) { pattern { x=int => f(x); } }
let doubled = transform({ x => x*2 })
part 1 = "21".parse { doubled }`,run(answers(int(42)))),
        staticCase('UserTerms03', 'a nested projection cannot hide an effectful actual callback',
            `fn transform(f: readonly fn(Int) -> Int) { pattern { x=int => f(x); } }
var n=0
let bad = transform({ x => n += x; n })`,'effect',at(3)),
        project('Receiver01', 'a mutating project method supports defaults, saved references and snapshots',
            `type Acc = { n:Int }
extension fn add(var self:Acc, amount:Int, scale:Int=2) {
    self.n += amount * scale
    if self.n > 5 { return self.n }
    0
}
var a=[Acc{n:1}]
let original=a
let saved=a[0].add
part 1=a[0].add(amount:2)
part 2=saved(3,4)
part 3=(a[0].n, original[0].n)`, run(answers(int(0),int(17),tuple(int(17),int(1))))),
        {id:'Receiver02', title:'a saved subscript receiver retains its declaring module witnesses',
            files:{'main.rl':`import { bump, read } from "./store.rl"
part 1=bump()
part 2=bump()
part 3=read()`,
            'store.rl':`type Box = { n:Int }
extension fn bump(var self:Box) { self.n += 1; return self.n }
type Store = { item:Box }
extension fn at(self:Store, k:Int) { self.item }
extension fn updated(self:Store, k:Int, item:Box) { Store{item:item} }
var store=Store{item:Box{n:1}}
export let bump=store[0].bump
export fn read() { store.item.n }`}, runs:[run(answers(int(2),int(3),int(3)))]},
        staticCase('Receiver03', 'an immutable value cannot supply a writable receiver',
            'type Box={n:Int}\nextension fn bump(var self:Box){self.n += 1}\nlet b=Box{n:1}\nb.bump()', 'type', at(4)),
        project('Receiver04', 'ranges use structural hashing in maps and sets',
            'var m:Map<Range,Int>={}\nm[2..5]=7\npart 1=m[Range{start:2,end:5}]\npart 2=set([2..5,2..5]).len()', run(answers(int(7),int(1)))),
        project('Index02', 'nested value updates evaluate keys once and keep bound mutators live',
            `type Cells<T> = { data: List<T> }
var reads = 0
var writes = 0
var keys = 0
fn key() { keys += 1
    0 }
extension fn at(self: Cells<_>, k: Int) { reads += 1
    self.data[k] }
extension fn updated(self: Cells<_>, k: Int, v) {
    writes += 1
    var data = self.data
    data[k] = v
    Cells{data:data}
}
var x = [Cells{data:[[3]]}]
let saved = x
x[key()][key()][key()] += 5
part 1 = (keys, reads, writes, saved[0].data[0][0], x[0].data[0][0])
let append = x[0][key()].push
append(9)
append(10)
part 2 = (keys, x[0].data[0])
x[0][key()].push(11)
part 3 = (keys, reads, writes, x[0].data[0])`,
            run(answers(tuple(int(3),int(1),int(1),int(3),int(8)),tuple(int(4),ints(8,9,10)),tuple(int(5),int(5),int(4),ints(8,9,10,11))))),
        project('Index03', 'plain assignment needs only the replacement operation',
            `type Box = { n:Int }
extension fn updated(self: Box, k: Int, value: Bool) {
    Box{n:if value { k } else { 0 }}
}
var x = Box{n:0}
x[7] = true
part 1 = x.n`, run(answers(int(7)))),
        staticCase('Index04', 'bound list mutation requires writable intermediate subscripts',
            'type Box = { xs: List<Int> }\nextension fn at(self: Box, k: Int) { self.xs }\nvar x=Box{xs:[1]}\nlet append=x[0].push', 'type', at(4)),
        staticCase('Index05', 'defaulted access requires a lookup returning Option',
            'type Box = { n:Int }\nextension fn lookup(self: Box, k: Int) { self.n }\npart 1=Box{n:4}[2, default:0]', 'type', at(3)),
        staticCase('Index06', 'a replacement must return its receiver type',
            'type Box = { n:Int }\nextension fn updated(self: Box, k, v) { 1 }\nvar x=Box{n:0}\nx[2]=3', 'type', at(4)),
        staticCase('Index07', 'read-only projections check the selected subscript method',
            'type Box = { n:Int }\nvar calls=0\nextension fn at(self: Box, k) { calls += 1\nself.n }\nlet g=pattern { n=int => Box{n:n}[0]; }\npart 1="3".parse { g }', 'effect'),
        project('Index08', 'a structural setter can update a sibling of its receiver', `type Box = { n:Int }
var xs = [Box{n:1}, Box{n:2}]
extension fn updated(self: Box, key: Int, value: Int) {
    xs[1] = Box{n:9}
    Box{n:value}
}
xs[0][0] = 7
part 1 = (xs[0].n, xs[1].n)`, run(answers(tuple(int(7),int(9))))),
        project('Grid01', 'rectangular bounds and row-major coordinates', `let g = [[1,2,3],[4,5,6]].grid()
let empty: Grid<Int> = [[],[]].grid()
part 1 = (g.contains_pos((2,1)), g.contains_pos((3,1)), g.contains_pos((0,-1)), g.contains_pos((100000000000000000000,0)))
part 2 = (g.only_position(4), g.only_position(3), empty.contains_pos((0,0)))`,
            run(answers(tuple(bool(true),bool(false),bool(false),bool(false)),tuple(tuple(int(0),int(1)),tuple(int(2),int(0)),bool(false))))),
        project('Grid02', 'only_position requires a match', 'part 1 = [[1]].grid().only_position(2)', run(errRun('requirement'))),
        project('Grid03', 'only_position rejects duplicate matches across rows', 'part 1 = [[1],[1]].grid().only_position(1)', run(errRun('requirement'))),
        project('Grid04', 'grid construction checks row widths', 'part 1 = [[1],[]].grid()', run(errRun('requirement'))),
        project('Cartesian01', 'Cartesian powers preserve order, repetitions and the empty product', `part 1 = [1,2].cartesian(repeat: 3).take(9)
part 2 = [7,7].cartesian(repeat: 1).take(3)
let empty: List<Int> = []
part 3 = empty.cartesian(repeat: 0).take(2)
part 4 = empty.cartesian(repeat: 3).take(1)
part 5 = [5].cartesian(repeat: 4).take(2)`, run(answers(
            list(ints(1,1,1),ints(1,1,2),ints(1,2,1),ints(1,2,2),ints(2,1,1),ints(2,1,2),ints(2,2,1),ints(2,2,2)),
            list(ints(7),ints(7)), list(list()), list(), list(ints(5,5,5,5))))),
        project('Cartesian02', 'pull only the needed source prefix and keep independent cursors', `var pulls = 0
let stream = cycled(0, next: { n => pulls += 1; n + 1 })
let rows = stream.cartesian(repeat: 3)
part 1 = (rows.take(0), stream.cartesian(repeat: 0).take(2), pulls)
let a = rows.iter()
let b = rows.iter()
part 2 = (a()!, a()!, b()!, a()!, pulls)
let finite = [4].cartesian(repeat: 2).iter()
part 3 = (finite()!, finite() == None, finite() == None)`, run(answers(
            tuple(list(),list(list()),int(0)),
            tuple(ints(1,1,1),ints(1,1,2),ints(1,1,1),ints(1,1,3),int(4)),
            tuple(ints(4,4),bool(true),bool(true))))),
        project('Cartesian03', 'negative powers fail when the view is constructed',
            'let rows = [1].cartesian(repeat: -1)\npart 1 = 0', run(errRun('requirement'))),
        project('Pairs01', 'distinct input positions and stable ordering within interleaved groups', `part 1 = [4,4,8].pairs().take(10)
part 2 = (0..5).pairs(by: { n => n % 2 }).take(10)
part 3 = [1].pairs().take(1)
part 4 = (0..0).pairs().take(1)`, run(answers(
            intPairs([4,4],[4,8],[4,8]), intPairs([0,2],[1,3],[0,4],[2,4]), list(), list()))),
        project('Pairs02', 'pull on demand, key once per item, fresh cursors and stable exhaustion', `var calls = []
fn parity(n) { calls.push(n); n % 2 }
let view = [0,1,2,3].pairs(by: parity)
part 1 = view.take(0)
part 2 = view.take(1)
part 3 = calls
let pull = view.iter()
part 4 = (pull()!, pull()!, pull() == None, pull() == None)
part 5 = calls`, run(answers(list(), intPairs([0,2]), ints(0,1,2),
            tuple(tuple(int(0),int(2)),tuple(int(1),int(3)),bool(true),bool(true)), ints(0,1,2,0,1,2,3)))),
        project('Grid05', 'grid enumeration uses coordinates and tests every tile once in row-major order', `let g = [[4,2,4],[1,4,3]].grid()
var visited = []
let keep = { tile => visited.push(tile); tile == 4 }
part 1 = g.enumerate().map { ((pos, _)) => pos }
part 2 = g.enumerate(keep)
part 3 = visited
part 4 = [7,8].enumerate()`, run(answers(
            intPairs([0,0],[1,0],[2,0],[0,1],[1,1],[2,1]),
            list(tuple(tuple(int(0),int(0)),int(4)),tuple(tuple(int(2),int(0)),int(4)),tuple(tuple(int(1),int(1)),int(4))),
            ints(4,2,4,1,4,3), intPairs([0,7],[1,8])))),
        project('Grid06', 'empty grids and filters with no matches yield empty lists', `let empty: Grid<Int> = [].grid()
let narrow: Grid<Int> = [[],[]].grid()
part 1 = empty.enumerate()
part 2 = narrow.enumerate { tile => fail("unexpected tile") }
part 3 = [[1]].grid().enumerate { tile => tile == 2 }`, run(answers(list(),list(),list()))),
        staticCase('Grid07', 'grid enumeration requires a Boolean predicate', 'part 1 = [[1]].grid().enumerate({ tile => 1 })', 'type'),
        project('Rank01', 'reusable descending text order and stable bounded ties', `let rows = [("az",1),("λ",2),("az",3),("az",4)]
let by_name = order { descending match { (name, _) => name; } }
part 1 = rows.rank(by_name, first: 3).map { ((_, i)) => i }
part 2 = rows.rank(order { ascending match { (name, _) => name; } }).map { ((_, i)) => i }`,
            run(answers(ints(2,1,3), ints(1,3,4,2)))),
        project('Rank02', 'caller-defined order preserves equivalence and caches keys', `var calls = 0
fn key(x) { calls += 1
    x }
fn even_first(a, b) { a % 2 < b % 2 }
let ordering = order { key using even_first }
part 1 = [3,2,1,4,5].rank(ordering, first: 0)
part 2 = calls
part 3 = [3,2,1,4,5].rank(ordering)
part 4 = calls`, run(answers(ints(),int(0),ints(2,4,3,1,5),int(5)))),
        staticCase('Rank03', 'ordering rejects a comparison returning an integer', 'part 1 = [1,2].rank(order { { x => x } using { (a,b) => a-b } })', 'type'),
        project('Contract01', 'positional function values can accept callbacks', `fn apply(f: fn(Int) -> Int, x, then) { then(f(x)) }
var calls = 0
fn tally(n) { calls += 1
    n }
let invoke = apply
part 1 = invoke({ x => x+1 }, 4, tally)
part 2 = calls`, run(answers(int(5),int(1)))),
        project('Contract02', 'project functions can require read-only callbacks',
            'fn guarded(f: readonly fn(Int) -> Int) { f(1) }\npart 1 = guarded({ x => x + 1 })', run(answers(int(2)))),
        staticCase('Contract02b', 'project callback restrictions reject captured writes',
            'fn guarded(f: readonly fn(Int) -> Int) { f(1) }\nvar n=0\npart 1=guarded({ x => n += x; n })', 'effect', at(3)),
        staticCase('Contract03', 'private module handles cannot escape inside a part',
            'import { make } from "./mod.rl"\npart 1 = [make()]', 'type', at(2),
            {'mod.rl':'local type Tree = { root: Int }\nexport fn make() { Tree{root:2} }'}),
        project('Contract04', 'a private handle can expose a printable value',
            'part 1 = bfs(0, { x => [x] }).distance_to(0)!', run(answers(int(0)))),
        staticCase('Contract05', 'nested instances of a public wrapper preserve private payload checks',
            'import { make } from "./mod.rl"\ntype Box<T> = { value:T }\npart 1 = Box{value:Box{value:make()}}', 'type', at(3),
            {'mod.rl':'local type Hidden = H\nexport fn make() { H }'}),
        project('Contract06', 'phantom type parameters do not escape into the host value',
            'type Marker<T> = Mark\nlet m: Marker<fn(Int) -> Int> = Mark\npart 1 = m',
            run(answers({Variant:{type:'main.rl::Marker',tag:'Mark',args:[]}}))),
        project('Contract07', 'callbacks may update captured state through lists of functions',
            `fn guard(f: fn(Int) -> Int) { f(1) }
var calls = 0
fn bad(x) { calls += 1
    x }
let ops = [guard]
part 1 = ops[0](bad)
part 2 = calls`, run(answers(int(1),int(1)))),
        project('Contract08', 'callable record fields may invoke callbacks that update state',
            `fn guard(f: fn(Int) -> Int) { f(1) }
var hits=0
let r = {work:guard}
part 1 = r.work({ n => hits += 1
    n })
part 2 = hits`, run(answers(int(1),int(1)))),
        project('Contract09', 'callbacks selected from storage can use fresh local mutation',
            `fn guard(f: fn(Int) -> Int) { f(3) }
let ops = [guard]
part 1 = ops[0]({ n => var m = n
    m += 2
    m })`, run(answers(int(5)))),
        project('Query01', 'embedded query control transfers target the source function and loop',
            `fn pick() {
    let answer = any x in [2] where if x == 2 { return 7 } else { false }
    0
}
var hits = 0
for x in [1,2,3] {
    let ignored = count y in [1] where if x == 1 { continue } else { true }
    let stop = all y in [1] where if x == 3 { break } else { true }
    hits += x
}
part 1 = (pick(), hits)`, run(answers(tuple(int(7),int(2))))),
        project('Query02', 'nested queries preserve binders, empty identities and filter order',
            `var calls = 0
fn term(n) { calls += 1
    n }
part 1 = sum term(x) for x in [1,2,3] where any y in [x] where y > 1
part 2 = calls
part 3 = (all x in 0..0 where false, any x in 0..0 where true)
part 4 = collect { let n = count x in [1,2] where if true { yield x
    true } else { false }
    yield n }`, run(answers(int(5),int(2),tuple(bool(true),bool(false)),ints(1,2,2)))),
        staticCase('Query03', 'query iteration does not make source break legal',
            'part 1 = any x in [1] where if true { break } else { false }', 'type', at(1)),
        staticCase('Query04', 'short-circuited operands are still type checked',
            'part 1 = true or 3', 'type', at(1)),
        project('Collect01', 'nested builders, explicit returns and captured iteration bindings',
            `fn batches(values) {
    collect {
        for x in values {
            if x == 0 { return [[0]] }
            yield collect { yield x
                yield x + 1 }
        }
    }
}
let functions = collect { for x in [2,4] { yield { () => x } } }
part 1 = batches([2,3])
part 2 = batches([2,0])
part 3 = functions.map({ f => f() })
let empty: List<Int> = collect {}
part 4 = empty`, run(answers(list(ints(2,3),ints(3,4)),list(ints(0)),ints(2,4),ints()))),
        staticCase('Collect02', 'a nested function cannot yield into its caller',
            'part 1 = collect { fn emit() { yield 1 }\n    emit() }', 'type', at(1)),
        staticCase('Collect03', 'yield requires a lexical collector', 'yield 1', 'type', at(1)),
        project('Bounds17', 'an alias constrains the items of any traversal', `concept Sortable { Iterable<Comparable> }
type Batch<T> = { items: List<T> }
extension fn iter(self: Batch<_>) { self.items.iter() }
fn ordered(xs: Sortable) { xs.sort() }
part 1 = ordered(Batch{items:[3,1,2]})
part 2 = ordered(["z","a"])`, run(answers(ints(1,2,3),list(text('a'),text('z'))))),
        project('Bounds18', 'a nested structural method resolves for each item type',
            `concept Batches { Iterable<Countable> }
type Item = { size:Int }
extension fn len(self:Item) { self.size }
fn sizes(xs:Batches) { collect { for x in xs { yield x.len() } } }
part 1 = sizes([Item{size:3},Item{size:5}])
part 2 = sizes(["🙂a",""])`, run(answers(ints(3,5),ints(2,0)))),
        staticCase('Bounds19', 'an item bound does not imply scalar arithmetic',
            'fn broken(xs: Iterable<Comparable>) { for x in xs { let v = x + 1 } }', 'type'),
        staticCase('Bounds20', 'a missing item operation is rejected at the generic call',
            'concept Batches { Iterable<Countable> }\nfn sizes(xs:Batches) { xs }\npart 1=sizes([1])', 'type', at(3)),
        project('Syntax10', 'a block capture can be skipped or invoked repeatedly', `syntax times {
    n=expr "do" action=block => { for i in 0..n { action() } };
}
var hits = 0
times { 0 do { hits += 10 } }
times { 3 do { hits += 2 } }
part 1 = hits`, run(answers(int(6)))),
        project('Syntax11', 'retained place captures freeze keys and update the live slot',
            `syntax slot { where_to=place => where_to; }
var keys = 0
fn key() { keys += 1
    0 }
var xs = [[1]]
let edit = slot { xs[key()][key()] }
xs[0] = [9]
edit({ n => n+2 })
edit({ n => n*2 })
part 1 = (keys, xs[0][0])`, run(answers(tuple(int(2),int(22))))),
        staticCase('Syntax12', 'place captures require a mutable root even when unused',
            'syntax ignore { slot=place => 0; }\nlet xs=[1]\npart 1=ignore { xs[0] }', 'type', at(3)),
        staticCase('Syntax13', 'computed values cannot be captured as places',
            'syntax slot { p=place => p; }\nlet x=slot { 1+2 }', 'syntax', at(2)),
        staticCase('Syntax14', 'a block capture owns its loop control',
            'syntax later { b=block => b; }\nwhile true { let work = later { { break } } }', 'type', at(2)),
        project('Syntax15', 'imported-style repeated clauses consume rows in source order',
            `syntax pairs { rows=many {
    a=expr ":" b=expr ";" => (a,b);
    a=expr ";" => (a,a);
} => rows; }
var calls=0
fn tick() { calls += 1
    calls }
part 1 = pairs { tick():tick(); tick(); }
let empty: List<(Int,Int)> = pairs {}
part 2 = empty`, run(answers(intPairs([1,2],[3,3]),list()))),
        project('Syntax16', 'a project receiver form accepts a pattern and keeps its lexical captures',
            `syntax matches(text) { rule=text_pattern => match text { rule(_) => true; _ => false; }; }
let digits = pattern { int; }
part 1 = ("23".matches { digits }, "x".matches { digits })
part 2 = "🙂30🙂41".scan { "🙂" int }`, run(answers(tuple(bool(true),bool(false)),ints(30,41)))),
        staticCase('Syntax17', 'repeated clauses must consume a recognizable row',
            'syntax broken { x=many { => 1; } => x; }', 'syntax'),
        {
            id: 'PatternTerm01', title: 'imported syntax composes with bundled pattern terms and lexical receiver expressions',
            files: {
                'rows.rl': 'export syntax row(delimiter) { field=text_pattern => pattern { sep(delimiter) { field }; }; }',
                'api.rl': 'export import { row } from "./rows.rl"',
                'main.rl': `import { row } from "./api.rl"
syntax table { field=text_pattern => pattern { lines { row(",") { field } }; }; }
part 1 = "1,2\\r\\n3".parse { table { int } }
part 2 = "\\r\\n\\n".parse { sections { int } }`,
            }, runs: [run(answers(list(ints(1,2),ints(3)),list()))],
        },
        project('PatternTerm02', 'separator mismatch retries the enclosing alternative',
            `let rows = pattern { sep(",") { ident } => 1; "a," => 2; }
part 1 = "a,".parse { rows }`, run(answers(int(2)))),
        project('PatternTerm03', 'recursion through a source pattern driver shares the active cursor',
            'let g = pattern { many { g } => 0; }\npart 1 = "x".parse { g }', run(errRun('grammar', at(1)))),
        staticCase('PatternTerm04', 'effectful pattern factories are checked even in an unused rule',
            'var n=0\nsyntax dirty { r=text_pattern => { n += 1\n r }; }\nlet g=pattern { dirty { int }; }', 'effect'),
        staticCase('PatternTerm05', 'a syntax projection used in a recognition sequence must produce Pattern',
            'syntax twice { n=expr => n+n; }\nlet g=pattern { twice { 3 }; }','type',at(2)),
        project('PatternTerm06', 'an empty computed separator reports the invoking term',
            'let delimiter = ""\npart 1 = "".parse { sep(delimiter) { int } }', run(errRun('requirement', at(2)))),
        project('Collections01', 'structural traversal supports search, enumeration and flattening',
            `type Batch = { items:List<Int> }
extension fn iter(self:Batch) { self.items.iter() }
let xs = Batch{items:[4,5,6]}
var visited = []
fn hit(n) { visited.push(n)
    n == 5 }
part 1 = (xs.find(hit)!, visited)
part 2 = xs.enumerate()
part 3 = xs.flat_map({ n => 0..(n-4) })
part 4 = (0..0).find({ n => true }) == None`, run(answers(tuple(int(5),ints(4,5)),intPairs([0,4],[1,5],[2,6]),ints(0,0,1),bool(true)))),
        project('Collections02', 'keyed views and set operations preserve insertion order and inputs',
            `var m:Map<Int,Option<Int>> = map()
m[8] = Some(2)
m[3] = None
m[8] = Some(7)
part 1 = (m.keys(), m.lookup(3) == Some(None), m.lookup(5) == None, m.len())
part 2 = m.values() == [Some(7), None]
let a=set([8,2,4])
let b=set([4,8,7])
part 3 = (a.union(b), a.intersection(b), a)`, run(answers(tuple(ints(8,3),bool(true),bool(true),int(2)),bool(true),tuple({List:[8,2,4,7].map(int)},{List:[8,4].map(int)},{List:[8,2,4].map(int)})))),
        project('Graph04', 'literal and runtime graph builders preserve order, direction and isolated vertices',
            `let pairs = [(3,1),(1,1),(3,1),(1,4)]
let d = digraph(vertices: 8..10, edges:pairs)
let u = graph(vertices:[8,9], edges:pairs)
let literal = graph { 8; 9; 3 -- 1; 1 -- 1; 1 -- 4; }
part 1 = (d.vertices(), d.neighbors(1), d.neighbors(8))
part 2 = (d.has_vertex(8), d.has_vertex(10), d.has_edge(3,1), d.has_edge(1,3), d.has_edge(10,3))
part 3 = (u.vertices() == literal.vertices(), u.neighbors(1), u.has_edge(1,3))
part 4 = bfs(3, d.neighbors).path_to(4)!`, run(answers(tuple(ints(8,9,3,1,4),ints(1,4),ints()),tuple(bool(true),bool(false),bool(true),bool(false),bool(false)),tuple(bool(true),ints(3,1,4),bool(true)),ints(3,1,4)))),
        staticCase('Graph05', 'edge endpoints and explicit vertices must have the same type',
            'let g = graph(vertices:[1], edges:[("a","b")])','type',at(1)),
        {
            id:'Library01', title:'domain imports work together with an empty prelude and preserve host encodings',
            library:{...await readLibrary(), 'std/prelude.rl':''},
            files:{'main.rl':`import { Text } from "std/core/text.rl"
import { Graph, digraph } from "std/graph/graph.rl"
import { bfs, distance_to } from "std/graph/bfs.rl"
import { Grid, grid } from "std/grid/grid.rl"
import { Direction } from "std/grid/direction.rl"
import { unwrap } from "std/core/option.rl"
let cells: Grid<Int> = [[1,2]].grid()
let direction: Direction = East
let arcs: Graph<Text> = digraph { "a" -> "b"; }
part 1 = (bfs("a", arcs.neighbors).distance_to("b")!, cells, "λ")
part 2 = (direction.left(), direction.step())`},
            runs:[run(answers(tuple(int(1),list(ints(1,2)),text('λ')),
                tuple({Variant:{type:'std/grid/direction.rl::Direction',tag:'North',args:[]}},tuple(int(1),int(0)))))],
        },
        project('Library02', 'full windows are independent across ring wraps and nested writes',
            `var windows = (0..7).windows(3)
let snapshot = windows
windows[0][2] = 90
part 1 = (windows[0], windows[1], snapshot[0], snapshot[3], snapshot[4])
part 2 = ((0..3).windows(1), (0..2).windows(3))`,
            run(answers(tuple(ints(0,1,90),ints(1,2,3),ints(0,1,2),ints(3,4,5),ints(4,5,6)),
                tuple(list(ints(0),ints(1),ints(2)),list())))),
        project('Library03', 'extrema open a user cursor once and stop at first exhaustion',
            `type Stream = { end:Int }
var opens=0
var pulls=0
extension fn iter(self:Stream) {
    opens += 1
    let next = (0..self.end).iter()
    { () => pulls += 1; next() }
}
part 1 = (Stream{end:3}.max(), opens, pulls)
part 2 = (Stream{end:1}.min(), opens, pulls)`,
            run(answers(tuple(int(2),int(1),int(4)),tuple(int(0),int(2),int(6))))),
        staticCase('Library04', 'source map initializer enforces hashable keys',
            'var dict=map()\ndict[[1,2]]=7','type',at(1)),
        project('Boundary01', 'a source-defined statement fragment captures one lexical block lazily',
            `syntax later { body=statements => body; }
var tally = 0
let job = later {
    let n = 4
    if true { tally += n }
    tally
}
let before = tally
part 1 = (before, job(), job())`, run(answers(tuple(int(0),int(4),int(8))))),
        project('Boundary02', 'empty statement bodies and existing braced block captures',
            `syntax wrap { body=block => body; }
syntax delay { action=statements => action; }
let a=wrap { { 9 } }
let b=delay { }
part 1=(a(), b())`, run(answers(tuple(int(9),{Unit:null})))),
        {
            id:'Boundary03', title:'a host supplies its capture vocabulary in Ravel source',
            files:{'main.rl':'import { saved } from "./helpers.rl"\nsyntax identity { x=saved => x; }\npart 1=identity { 42 }',
                'helpers.rl':'export import { saved } from "std/prelude.rl"'},
            library:{'std/core/fragments.rl':'export syntax fragment expression = __expr',
                     'std/prelude.rl':'import { expression } from "./core/fragments.rl"\nexport syntax fragment saved = expression'},
            runs:[run(answers(int(42)))],
        },
        {
            id:'Boundary04', title:'capture spellings are supplied by the selected prelude',
            files:{'main.rl':'syntax id { x=expr => x; }'},
            library:{'std/prelude.rl':''}, invalid:err('compile','syntax',at(1)),
        },
        staticCase('Boundary05','project code cannot bind a raw parser capture',
            'syntax fragment forged = __expr','syntax',at(1)),
        staticCase('Boundary06','a remaining-statements capture must end its clause',
            'syntax bad { body=statements "end" => body; }','syntax',at(1)),
        staticCase('Boundary07','captured statements are not an inline outer loop',
            'syntax later { body=statements => body; }\nwhile true { let f = later { break } }','type',at(2)),
        staticCase('Boundary08','only a block fragment can be stripped of its outer braces',
            'syntax fragment bad = contents(expr)','syntax',at(1)),
        project('Boundary09', 'six native data names and the source type vocabulary work together',
            `type Scores = alias Array<Int>
let label:Text = "01"
let token:Pattern<Int> = pattern { int; }
let path:Range = 1..4
let scores:Scores = [1,2,3]
let cells:Grid<Int> = [scores].grid()
let edges:Graph<Int> = graph { 1 -- 2; 3; }
let keys:Set<Int> = set([2,2,3])
var table:OrderedMap<Int,Int> = {}
table[1] = cells[(1,0)]
let same:Map<Int,Int> = table
part 1 = (label.parse { token }, path.len(), same[1])
part 2 = (edges.has_edge(2,1), keys.len())`,
            run(answers(tuple(int(1),int(3),int(2)),tuple(bool(true),int(2))))),
        project('Concept01', 'the retired keyword can name an ordinary binding',
            'let constraint = 7\npart 1 = constraint', run(answers(int(7)))),
        staticCase('Concept02', 'a public declaration requires the new spelling',
            'export constraint Counted { len() -> Int }', 'syntax', at(1)),
        staticCase('Concept03', 'concept is reserved as a binding name',
            'let concept = 7', 'syntax', at(1)),
        staticCase('Boundary10','project modules cannot bypass the runtime binding boundary',
            'part 1 = __len([1,2])','type',at(1)),
        {
            id:'Boundary11', title:'collection modules work through selective imports with an empty prelude',
            library:{...await readLibrary(), 'std/prelude.rl':''},
            files:{
                'main.rl':'import { solve } from "./lib/solve.rl"\npart 1=solve([4,7,4])',
                'lib/solve.rl':`import { List, push } from "std/core/array.rl"
import { Map, map, keys } from "std/core/map.rl"
import { Set, set, contains } from "std/collections/set.rl"
export fn solve(input: Array<Int>) {
    var values: List<Int> = input
    values.push(9)
    var table: Map<Int,Int> = map()
    table[4] = 2
    table[7] = 1
    let groups: Set<Int> = set(values)
    let counts: OrderedMap<Int, Int> = table
    (input, values, counts.keys(), counts[4], groups.contains(9))
}`,
            }, runs:[run(answers(tuple(ints(4,7,4), ints(4,7,4,9), ints(4,7), int(2), bool(true))))],
        },
        {
            id:'Boundary12', title:'domain concepts bind native defaults and user methods without a prelude',
            library:{...await readLibrary(), 'std/prelude.rl':''},
            files:{'main.rl':`import { Countable, Indexable, Iterable, Hashable, Comparable } from "std/core/concepts.rl"
import { fold } from "std/collections/reduce.rl"
type Batch = { n:Int }
extension fn len(self: Batch) { self.n }
fn size(xs:Countable) { xs.len() }
fn first(xs:Indexable<Int,Int>) { xs.at(0) }
fn total(xs:Iterable<Int>) { xs.fold(0, { (a,b) => a+b }) }
concept RankedKey { Comparable; Hashable }
fn precedes(x:RankedKey, y) { x < y }
part 1 = (size([7,4]), size(Batch{n:9}), first([3,4]), total([2,3]))
part 2 = precedes(3,8)`},
            runs:[run(answers(tuple(int(2),int(9),int(3),int(5)),bool(true)))],
        },
        {
            id:'Boundary13', title:'selective graph, collection and ordering imports compose without a prelude',
            library:{...await readLibrary(), 'std/prelude.rl':''},
            files:{'main.rl':`import { bfs, distance_to } from "std/graph/bfs.rl"
import { dijkstra, edge } from "std/graph/dijkstra.rl"
import { map } from "std/collections/transform.rl"
import { take } from "std/collections/selection.rl"
import { adjacent_pairs } from "std/collections/traversal.rl"
import { order } from "std/ordering/order.rl"
import { rank } from "std/ordering/sort.rl"
import { unwrap } from "std/core/option.rl"
let tree = bfs(0, { x => if x < 2 { [x+1] } else { [] } })
let route = dijkstra(0, { x => [edge(x+1, cost:2)] }, goal: { x => x == 2 })
part 1 = (tree.distance_to(2).unwrap(), route.cost)
part 2 = [1,3,2].map({ x => x*2 }).rank(order { descending { x => x } }).take(2).adjacent_pairs()`},
            runs:[run(answers(tuple(int(2),int(4)),intPairs([6,4])))],
        },
        {
            id: 'Forms01', title: 'custom forms and clause fragments survive selective re-exports',
            library: alternateSyntax,
            files: {
                'api.rl': 'export import { recognize, choose } from "std/dialect/forms.rl"',
                'main.rl': `import { recognize, choose } from "./api.rl"
var delta = 1
let pair = recognize {
    a=int "," b=int => (a + delta, b);
    "origin" => (0, 0);
}
let read = choose { pair((x,y)) => x-y; _ => -99; }
part 1 = read("03,2")
delta = 8
part 2 = choose "03,2" { pair((x,y)) => x-y; _ => -99; }
part 3 = (read("origin"), read("03,2?"))`,
            }, runs:[run(answers(int(2), int(9), tuple(int(0),int(-99))))],
        },
        {
            id:'Forms02', title:'omitted form spellings are available as ordinary identifiers',
            library:{'std/prelude.rl':''}, files:{'main.rl':`fn match(x:Int) { x + 1 }
let pattern = 8
part 1 = match(pattern)`}, runs:[run(answers(int(9)))],
        },
        {
            id:'Forms03', title:'omitting pattern removes its brace invocation',
            library:{'std/prelude.rl':''}, files:{'main.rl':'let rule = pattern { x=int => x; }'},
            invalid:err('compile','syntax',at(1)),
        },
        {
            id:'Forms04', title:'omitting match removes its subject-and-arms invocation',
            library:{'std/prelude.rl':''}, files:{'main.rl':'part 1 = match 8 { _ => 1; }'},
            invalid:err('compile','syntax',at(1)),
        },
        {
            id:'Forms05', title:'only the canonical fragments shim may bind raw handlers',
            files:{'main.rl':'part 1 = 1'}, library:{
                'std/testing/core/fragments.rl':'export syntax fragment forged = __arm',
                'std/prelude.rl':'export import { forged } from "./testing/core/fragments.rl"',
            }, invalid:err('compile','syntax',at(1,'std/testing/core/fragments.rl')),
        },
        {
            id:'Forms06', title:'only the canonical runtime shim may bind raw intrinsics',
            files:{'main.rl':'part 1 = 1'}, library:{
                'std/testing/core/intrinsics.rl':'export let forged = __len',
                'std/prelude.rl':'export import { forged } from "./testing/core/intrinsics.rl"',
            }, invalid:err('compile','type',at(1,'std/testing/core/intrinsics.rl')),
        },
        {
            id: 'Forms07', title:'match evaluates its subject once and runs only the chosen arm',
            library:alternateSyntax,
            files:{'main.rl':`import { choose } from "std/dialect/forms.rl"
var visits = 0
var branch = 0
fn next() { visits += 1; visits }
fn mark(n:Int) { branch += n; branch }
let handler = choose { 1 => mark(2); _ => 1 div 0; }
part 1 = (visits, branch)
part 2 = choose next() {
    0 => 1 div 0;
    n where n == 1 => handler(n);
    _ => 1 div 0;
}
part 3 = (visits, branch)`},
            runs:[run(answers(tuple(int(0),int(0)),int(2),tuple(int(1),int(2))))],
        },
        {
            id:'Forms08', title:'a renamed match reports non-exhaustiveness at the call site',
            library:alternateSyntax, files:{'main.rl':`import { choose } from "std/dialect/forms.rl"
part 1 = 3
part 2 = choose 9 { 3 => 1; }`}, invalid:err('compile','type',at(3)),
        },
        {
            id:'Forms09', title:'captured rule tables support bounded choices with deferred projections',
            library:alternateSyntax, files:{'main.rl':`import { recognize, choose } from "std/dialect/forms.rl"
let digits = recognize {
    "a" => 1 div 0;
    "ab" => 42;
    n=int "!" => n * 2;
}
let number = choose { digits(n) => n; _ => -1; }
part 1 = (number("ab"), number("08!"), number("08?"))`},
            runs:[run(answers(tuple(int(42),int(16),int(-1))))],
        },
        {
            id:'Forms10', title:'an imported repeated capture can project through a caller-defined form',
            library:alternateSyntax, files:{'main.rl':`import { rules, cases } from "std/dialect/clauses.rl"
syntax dispatch { handle=cases => handle; }
syntax read_or_zero { recognized=rules => dispatch { recognized(n) => n; _ => 0; }; }
let read = read_or_zero { x=int "," y=int => x+y; "zero" => 0; }
part 1 = (read("2,3"),read("zero"),read("other"))`},
            runs:[run(answers(tuple(int(5),int(0),int(0))))],
        },
        staticCase('Forms11', 'the retired Grammar name is absent from the public prelude',
            'let value: Grammar<Int> = pattern { int; }', 'type', at(1)),
        {
            id:'Forms12', title:'a projected optional-head form evaluates its prefix ahead of brace captures',
            library:alternateSyntax, files:{'main.rl':`import { expression } from "std/core/fragments.rl"
import { cases } from "std/dialect/clauses.rl"
syntax score [expression] { bonus=expression ";" choices=cases => { subject => bonus + choices(subject) }; }
var order=0
fn tick(n: Int) { order = order * 10 + n; n }
part 1 = score tick(1) { tick(2); 1 => tick(3); _ => 1 div 0; }
part 2 = order`}, runs:[run(answers(int(5),int(123)))],
        },
        staticCase('Intrinsic01', 'project files cannot import the private intrinsic module',
            'import { storage_len } from "std/core/intrinsics.rl"','module',at(1)),
        {
            id:'Intrinsic02', title:'custom library modules must explicitly bind native operations',
            files:{'main.rl':'part 1 = f()'}, library:{'std/prelude.rl':'export fn f() { __len([1]) }'},
            invalid:err('compile','type',at(1,'std/prelude.rl')),
        },
        {
            id:'Intrinsic03', title:'a source-defined recognizer factory enforces its read-only callback',
            files:{'main.rl':`var calls=0
let bad = driver({ (input,start,end) => calls += 1; (end, calls) })
part 1=0`}, library:{
                'std/core/intrinsics.rl':'export type PatternInput = opaque',
                'std/core/pattern.rl':`import { PatternInput } from "./intrinsics.rl"
export type Pattern<T> = opaque { run: fn(PatternInput,Int,Int) -> (Int,T) }
export fn driver(step: readonly fn(PatternInput,Int,Int) -> (Int,Int)) { Pattern {run: step} }`,
                'std/prelude.rl':'export import {driver} from "./core/pattern.rl"',
            }, invalid:err('compile','effect',at(2)),
        },
        {
            id:'Layer01', title:'higher library modules cannot call the raw runtime',
            files:{'main.rl':'part 1 = size([1])'},
            library:{
                'std/core/intrinsics.rl':'export let raw = __len',
                'std/collections/bad.rl':'import { raw } from "../core/intrinsics.rl"\nexport fn size(xs) { raw(xs) }',
                'std/prelude.rl':'export import { size } from "./collections/bad.rl"',
            }, invalid:err('compile','module',at(1,'std/collections/bad.rl')),
        },
        {
            id:'Layer02', title:'core wrappers cannot re-export a raw binding',
            files:{'main.rl':'import { raw } from "std/core/leak.rl"'},
            library:{
                'std/core/intrinsics.rl':'export let raw = __len',
                'std/core/leak.rl':'export import { raw } from "./intrinsics.rl"',
                'std/prelude.rl':'',
            }, invalid:err('compile','module',at(1,'std/core/leak.rl')),
        },
        staticCase('Layer03', 'a lexical extension cannot read an opaque representation',
            'extension fn inspect(self: Text) { self.scalars }', 'type', at(1)),
        project('Layer04', 'a project recognizer uses the same bounded operations as the library',
            `import { make_pattern, after, reject } from "std/core/pattern.rl"
let bang = make_pattern({ (input, start, end) =>
    let next = input.after(start, end, "!")
    if next == start { input.reject(start, "!") }
    (next, next - start)
})
part 1 = "!!!".parse { many { bang } }`, run(answers(ints(1,1,1)))),
        staticCase('Layer05', 'the public recognizer factory rejects captured writes',
            `import { make_pattern } from "std/core/pattern.rl"
var hits = 0
let bad = make_pattern({ (input, start, end) => hits += 1; (end, hits) })`, 'effect', at(3)),
        project('Layer06', 'a project recognizer cannot split a Unicode scalar',
            `import { make_pattern } from "std/core/pattern.rl"
let bad = make_pattern({ (input, start, end) => (start + 1, 0) })
part 1 = "🦀".parse { bad }`, run(errRun('bounds'))),
        {
            id:'Layer07', title:'higher modules must supply an opaque record representation',
            files:{'main.rl':'part 1 = 0'},
            library:{
                'std/collections/bad.rl':'export type Handle = opaque',
                'std/prelude.rl':'export import { Handle } from "./collections/bad.rl"',
            }, invalid:err('compile','type',at(1,'std/collections/bad.rl')),
        },
        project('Layer08', 'a cursor captured by a project cannot outlive its recognition callback',
            `import { make_pattern, after } from "std/core/pattern.rl"
let capture = make_pattern({ (input, start, end) => (end, input) })
let old = "abc".parse { capture }
part 1 = old.after(0, 3, "a")`, run(errRun('grammar'))),
        project('Layer09', 'nested recognition restores the parent cursor',
            `import { make_pattern, after } from "std/core/pattern.rl"
let nested = make_pattern({ (input, start, end) =>
    let n = "7".parse { int }
    (input.after(start, end, "a"), n)
})
part 1 = "a".parse { nested }`, run(answers(int(7)))),
        project('Layer10', 'a nested recognizer cannot report a mismatch on its parent input',
            `import { make_pattern, reject } from "std/core/pattern.rl"
let nested = make_pattern({ (outer, start, end) =>
    let inner = make_pattern({ (_, lo, hi) => outer.reject(end, "wrong input"); (hi, 1) })
    let n = "x".parse { inner }
    (end, n)
})
part 1 = "abc".parse { nested }`, run(errRun('grammar'))),
        {
            id: 'Visibility01', title: 'module declarations are public and imports read the owning cell',
            files: {
                'lib.rl': `local let step = 2
var ticks = 0
fn advance() { ticks += step }
type Clock = { start: Int }
local extension fn offset(self: Clock) { self.start + ticks }
extension fn read(self: Clock) { self.offset() }
concept Readable { read() -> Int }
let initial = Clock {start: 10}
syntax keep { x=expr => x; }`,
                'main.rl': `import { Clock, initial, ticks, advance, Readable, keep } from "./lib.rl"
fn read(item: Readable) { item.read() }
part 1 = keep { read(initial) }
advance()
part 2 = (ticks, initial.read())`,
            }, runs: [run(answers(int(10), tuple(int(2), int(12))))],
        },
        staticCase('Visibility02', 'a local helper is hidden',
            'import { helper } from "lib.rl"', 'module', at(1), {'lib.rl': 'local fn helper() { 42 }'}),
        staticCase('Visibility03', 'an imported variable cannot be assigned',
            'import { n } from "lib.rl"\nn += 1', 'type', at(2), {'lib.rl': 'var n = 0'}),
        staticCase('Visibility04', 'local requires a declaration', 'local part 1 = 1', 'syntax', at(1)),
        staticCase('Visibility05', 'local is only for module declarations', 'fn f() { local let x = 1 }', 'syntax', at(1)),
        staticCase('Visibility06', 'a local type is hidden with its constructors',
            'import { State } from "lib.rl"', 'module', at(1), {'lib.rl': 'local type State = Ready | Done'}),
        {
            id: 'Output01', title: 'owner projections travel with values and work inside generic calls',
            files: {
                'lib.rl': String.raw`type Ticket = opaque { n:Int }
fn ticket(n) { Ticket { n:n } }
extension fn encode(self: Ticket) { { id:self.n } }
extension fn display(self: Ticket) { "#\(self.n)" }
extension fn debug(self: Ticket) { "Ticket(\(self.n))" }`,
                'main.rl': String.raw`import { ticket } from "lib.rl"
fn render(x: Display) { "id=\(x)" }
let item = ticket(7)
part 1 = [item]
part 2 = "\(render(item)) \(debug: item)"`,
            }, runs: [run(answers(list(record({id:int(7)})), text('id=#7 Ticket(7)')))],
        },
        project('Output02', 'library encodings compose in containers', String.raw`part 1 = (set([3,2,3]), [[4,5]].grid(), 0..2)
part 2 = "\(set([3,2,3])) \([[4,5]].grid()) \(0..2)"`,
            run(answers(tuple(ints(3,2), list(ints(4,5)), record({start:int(0), end:int(2)})), text('Set[3, 2] 4 5 0..2')))),
        project('Output03', 'nested interpolations evaluate once from left to right', String.raw`var n = 0
fn tick() { n += 1; n }
part 1 = "🐈 \(tick()) \("nested \(tick())") \\(literal)"
part 2 = n`, run(answers(text('🐈 1 nested 2 \\(literal)'), int(2)))),
        staticCase('Output04', 'projection cycles through storage are rejected',
            'type Bad = Loop\nextension fn encode(self: Bad) { [self] }\npart 1 = Loop', 'type', at(3)),
        staticCase('Output05', 'opaque data requires an explicit representation',
            'type Secret = opaque { n:Int }\npart 1 = Secret { n:42 }', 'type', at(2)),
        staticCase('Output06', 'a formatter cannot mutate captured state', String.raw`var n = 0
type T = One
extension fn display(self: T) { n += 1; "one" }
part 1 = "\(One)"`, 'effect', at(3)),
        staticCase('Output07', 'interpolation needs an expression', String.raw`part 1 = "\()"`, 'syntax', at(1)),
        project('Order20', 'plain sort keeps provably read-only callbacks in pattern projections',
            'let g=pattern { n=int => [n,0].sort(); }\npart 1="3".parse { g }',run(answers(ints(0,3)))),
        project('List01', 'array imports and the prelude retain mutating places',
            'import { push, pop_last } from "std/core/array.rl"\nvar xs=[[1]]\nlet append=xs[0].push\nappend(2)\npart 1=(xs[0].pop_last(),xs[0])\npart 2=([2,7,3].reversed(), (0..0).enumerate().reversed())',run(answers(tuple(int(2),ints(1)),tuple(ints(3,7,2),list())))),
        project('List02', 'list end operations produce independent values in button closures', `let button = pattern {
    "[" n=int "]" => { $0.appending(n) };
    "[bksp]" => { $0.drop_last() };
}
let append = "[9]".parse { button }
let back = "[bksp]".parse { button }
let original = [1,2]
let extended = append(original)
let empty: List<Int> = []
part 1 = (original, extended, back(extended), back(original))
part 2 = (append(empty), back(empty), back([5]))
part 3 = ["a"].appending("b").drop_last()`, run(answers(
            tuple(ints(1,2), ints(1,2,9), ints(1,2), ints(1)), tuple(ints(9), list(), list()), list(text('a'))))),
        project('Review01', 'read-only ranking preserves key and comparison evidence',
            `let by_value=order { descending { x => x } }
let g=pattern { n=int => ([n,0].rank(by_value), counter([n,n]).least_common()); }
part 1="3".parse { g }`,run(answers(tuple(ints(3,0),intPairs([3,2]))))),
        staticCase('Review02','an effectful projected key stays effectful',
            'var called=0\nfn key(n) { called += 1\n n }\nlet g=pattern { n=int => [n].rank(order { ascending key }); }','effect'),
        staticCase('Review03','an effectful comparator stays effectful through a forwarding factory',
            'var hits=0\nfn cmp(a,b) { hits += 1\n a<b }\nfn wrap(f) { {key:{ x => x },before:f} }\nlet g=pattern { n=int => [n,0].rank(wrap(cmp)); }','effect'),
        project('Review04','zero demand skips cursor creation and bounded traversal never overpulls',
            `type Stream={limit:Int}
var opens=0
var pulls=0
extension fn iter(self:Stream) { opens += 1
    let next=(0..self.limit).iter()
    { () => pulls += 1
        next() } }
let s=Stream{limit:999999999999999999999999}
part 1=(s.take(0),opens,pulls)
part 2=(s.take(2),opens,pulls)
part 3=Stream{limit:1}.take(3)
part 4=pulls`,run(answers(tuple(ints(),int(0),int(0)),tuple(ints(0,1),int(1),int(2)),ints(0),int(4)))),
        project('Review05','requirement failure is attributed to the library caller',
            'fn bad() { [1].take(-1) }\npart 1=bad()',run(errRun('requirement',at(1)))),
        project('Review06','callback failures retain their own caller location',
            'fn bad(n) { fail("bad item") }\npart 1=[1].map(bad)',run(errRun('requirement',at(1)))),
        staticCase('Review07','unrelated records cannot masquerade as BFS results',
            'let fake={start:0,distances:map(),parents:map()}\npart 1=fake.path_to(1) == None','type'),
        project('Review08','an edited BFS parent cycle terminates with a diagnostic',
            'var tree=bfs(0, { n => if n==0 { [1] } else { [] } })\ntree.parents[1]=1\npart 1=tree.path_to(1)!',run(errRun('requirement',at(3)))),
        project('Review09','unreachable weighted goals are data and parallel edges record one predecessor',
            `fn moves(n) { if n==0 { [edge(1,cost:1),edge(1,cost:1),edge(2,cost:1)] }
    else { if n==1 or n==2 { [edge(3,cost:1),edge(3,cost:1)] } else { [] } } }
let r=try_dijkstra(0,moves,goal:{ n => n==3 })!
part 1=(r.cost,r.parents[1],r.parents[3])
part 2=match try_dijkstra(0,moves,goal:{ n => n==9 }) { None=>true; Some(_)=>false; }`, run(answers(tuple(int(2),ints(0),ints(1,2)),bool(true)))),
        project('Review10','try_dijkstra still reports invalid weights',
            'let r=try_dijkstra(0,{ n => [edge(1,cost:0)] },goal:{ n => n==1 })',run(errRun('requirement',at(1)))),
        project('Review11','generic initializer, bound removal, reinsertion order and snapshots',
            `var m:Map<Int,Int>=map()
m[1]=1
m[2]=2
let snapshot=m
let drop=m.remove
part 1=(drop(1),drop(1))
m[1]=3
part 2=(m.keys(),snapshot.keys(),m[1]>=2)
var sets=[set([2,1,3])]
part 3=(sets[0].remove(1),sets[0].remove(9),sets[0])`,run(answers(tuple(bool(true),bool(false)),tuple(ints(2,1),ints(1,2),bool(true)),tuple(bool(true),bool(false),{List:[int(2),int(3)]})))),
        staticCase('Review12','key removal needs a mutable place','let xs=set([1])\npart 1=xs.remove(1)','type',at(2)),
        staticCase('Review13','key removal checks the key type','var xs=set([1])\npart 1=xs.remove("a")','type',at(2)),
        project('Review14','text subscripts use Unicode scalar positions',
            `let s="a🙂é"
part 1=(s[0],s[1],s[2])`,run(answers(tuple({Char:'a'},{Char:'🙂'},{Char:'é'})))),
        project('Review15','text construction, joins and slices use scalar order',
            `type Letters={s:Text}
extension fn iter(self:Letters) { self.s.iter() }
let s=text(Letters{s:"a🙂é"})
let empty:List<Text>=[]
part 1=(s,s.slice(1..4),s.slice(4..4))
part 2=(["","🙂",""].join("/"),empty.join("x"))
part 3=text(s.take(2))`,run(answers(tuple(text('a🙂é'),text('🙂é'),text('')),tuple(text('/🙂/'),text('')),text('a🙂')))),
        project('Review16','slicing preserves original resource coordinates through nested scans',
            'let piece=#resource("input.txt").slice(2..5).slice(1..3)\npart 1=piece.parse { "🙂" int }',run(errRun('parse',at(2),inputAt([2,3],[2,4])),input('α\nq🙂x'))),
        project('Review17','out-of-range slices fail at the invoking source',
            'part 1="🙂".slice(0..999999999999999999999)',run(errRun('bounds',at(1)))),
        project('Review18','minimum and maximum retain the first equivalent item',
            `type Card={n:Int,id:Int}
extension fn before(self:Card,other:Card){self.n<other.n}
let xs=[Card{n:2,id:1},Card{n:1,id:2},Card{n:2,id:3},Card{n:1,id:4}]
part 1=(xs.min().id,xs.max().id)
part 2=(0..5).max()`,run(answers(tuple(int(2),int(1)),int(4)))),
        project('Review19','empty maximum follows the minimum requirement contract',
            'part 1=(0..0).max()',run(errRun('requirement',at(1)))),
        staticCase('Review20','a factory with a possible early return cannot promise its callbacks',
            `var writes=0
fn dirty(x) { writes += 1
   x }
fn make(f) { {key:f, before:{ (a,b) => a<b }, extra: if true { return {key:dirty,before:{ (a,b) => a<b },extra:0} } else { 1 }} }
let r=pattern { n=int => [n,0].rank(make({ x => x })); }`,'effect'),
        project('Review22','compact type initializers preserve enclosing syntax delimiters',
            `syntax bounds { lo=expr ".." hi=expr => (lo,hi); }
part 1=bounds { if true {
    var xs:List<Int>=[3]
    xs[0]
} else { 0 } .. 5 }`,run(answers(tuple(int(3),int(5))))),
        project('Case01', 'conditional patterns evaluate the subject once and scope captures to the successful branch',
            `var calls=0
fn read(v) { calls += 1
    v }
let n=70
let present=if case Some(n)=read(Some(8)) { n+1 } else { n }
let absent=if case Some(n)=read(None) { n+1 } else if case [a,b]=[3,4] { a+b } else { n }
part 1=(present,absent,calls,n)
part 2=if case Some(x)=Some(3) { x }`,run(answers(tuple(int(9),int(7),int(2),int(70)),{Unit:null}))),
        project('Case02','while case binds afresh and preserves loop control and the final failed pull',
            `let next=(0..8).iter()
var hits=0
fn pull() { hits+=1
    next() }
let callbacks=collect { while case Some(n)=pull() {
    if n==1 { continue }
    if n==4 { break }
    yield { () => n }
} }
part 1=(callbacks.map({ f => f() }),hits)
let rest=collect { while case Some(n)=pull() { yield n } }
part 2=(rest,hits)`,run(answers(tuple(ints(0,2,3),int(5)),tuple(ints(5,6,7),int(9))))),
        staticCase('Case03','conditional bindings stay out of the else branch','part 1=if case Some(hidden)=Some(2) { hidden } else { hidden }','type',at(1)),
        staticCase('Case04','a mismatching body is still checked','while case Some(x)=3 { }','type',at(1)),
        project('Case05','guarded arms check patterns first and preserve order and callback effects',
            `var calls=0
fn keep(n) { calls+=1
    n>1 }
let f=match { Some(n) where keep(n) => n; Some(_) => -1; None => 0; }
let on=true
part 1=([None,Some(0),Some(3)].map(f),calls)
part 2=match 4 { x where on => x; _ => 0; }`,run(answers(tuple(ints(0,-1,3),int(2)),int(4)))),
        staticCase('Case06','guards must be boolean','part 1=match 2 { n where n => true; _ => false; }','type',at(1)),
        project('Case07','text recognition in a case header preserves fatal projection errors',
            'let g=pattern { n=int => 1 div n; }\npart 1=if case g(n)="0" { n } else { -1 }',run(errRun('arithmetic',at(1)))),
        project('Select01','selection is lazy, composable and supports an enormous source',
            `var visits=0
fn even(n) { visits+=1
    n%2==0 }
let xs=(0..99999999999999999999).select { n where even(n) => n+1 }
let ys=xs.select { n where n>=3 => n*10 }
part 1=(visits,ys.take(0),visits)
part 2=(ys.take(2),visits)
part 3=(xs.take(1),visits)`,run(answers(tuple(int(0),ints(),int(0)),tuple(ints(30,50),int(5)),tuple(ints(1),int(6))))),
        project('Select02','each cursor is independent and exhaustion is sticky',
            `type Feed={n:Int}
var opens=0
var pulls=0
extension fn iter(self:Feed) { opens+=1
    let next=(0..self.n).iter()
    { () => pulls+=1
        next() } }
let ys=Feed{n:2}.select { n where n==1 => n }
let a=ys.iter()
let b=ys.iter()
part 1=(opens,pulls,a()!,b()!,pulls)
part 2=(a()==None,a()==None,pulls)`,run(answers(tuple(int(2),int(0),int(1),int(1),int(4)),tuple(bool(true),bool(true),int(5))))),
        project('Select03','named text patterns and captured guarded arms agree on eager and lazy selection',
            `let number=pattern { int; }
let xs=["x","2","-1","5"]
let eager=xs.filter_map(matching { number(n) where n>0 => n })
part 1=(eager,xs.select { number(n) where n>0 => n }.take(8))`,run(answers(tuple(ints(2,5),ints(2,5))))),
        project('Select04','selection captures the receiver once and reads the guard at pull time',
            `var source=[1,2,3]
var reads=0
fn read() { reads+=1
    source }
var floor=0
let xs=read().select { n where n>=floor => n }
source=[9]
floor=2
part 1=(reads,xs.take(3))
floor=3
part 2=(reads,xs.take(3))`,run(answers(tuple(int(1),ints(2,3)),tuple(int(1),ints(3))))),
        staticCase('Select05','pulling an effectful selection in a read-only projection is rejected',
            'var visits=0\nfn bump(n) { visits+=1\n n }\nlet rule=pattern { n=int => [n].select { x => bump(x) }.take(1); }','effect'),
        project('Graph06','arcs are ordered by vertex then neighbor, with one occurrence per self-loop',
            `let u=graph { 9; 2 -- 1; 2 -- 2; 1 -- 2; }
let d=digraph(vertices:u.vertices(), edges:u.arcs())
part 1=(u.vertices(),u.arcs(),d.arcs())
part 2=(digraph { 2 -> 1; 1 -> 3; }).arcs()`,run(answers(tuple(ints(9,2,1),intPairs([2,1],[2,2],[1,2]),intPairs([2,1],[2,2],[1,2])),intPairs([2,1],[1,3])))),
        project('Graph01', 'graph syntax evaluates endpoints once and preserves ordered adjacency', `var n = 0
fn tick() { n += 1
    n }
let g = graph { tick() -- tick(); 1 -- 3; 1 -- 2; 4; }
part 1 = (n, g.neighbors(1), g.neighbors(2), g.neighbors(4))
let d: Graph<Int> = digraph {}
part 2 = true`, run(answers(tuple(int(2),ints(2,3),ints(1),ints()),bool(true)))),
        staticCase('Graph02', 'a directed graph rejects an undirected edge', 'let g=digraph { 1 -- 2; }', 'syntax', at(1)),
        staticCase('Graph03', 'graph construction checks endpoint hashability', 'let g=graph { [1] -- [2]; }', 'type', at(1)),
        project('Bounds21', 'a nominal ordering supplies comparisons, minimum and stable sorting',
            `type Card = { value:Int, id:Int }
extension fn before(self:Card, other:Card) { self.value < other.value }
concept Sortable { Iterable<Comparable> }
fn ordered(xs:Sortable) { xs.sort() }
let a=Card{value:2,id:1}
let b=Card{value:1,id:2}
let c=Card{value:2,id:3}
part 1 = ordered([a,b,c]).map({ card => card.id })
part 2 = (a < b, a > b, a <= c, c >= a, [a,b].min().id)`, run(answers(ints(2,1,3),tuple(bool(false),bool(true),bool(true),bool(true),int(2))))),
        staticCase('Bounds22', 'custom comparison effects are checked in a read-only projection',
            `type Card = { n:Int }
var calls=0
extension fn before(self:Card, other:Card) { calls += 1
    self.n < other.n }
let rule=pattern { n=int => Card{n:n} < Card{n:3}; }`, 'effect'),
        project('Core01', 'unwrap composes with both nominal methods and generic option results',
            `type Box<T> = { value:T }
extension fn unwrap(self:Box<_>) { self.value }
fn demand(x) { x! }
part 1 = (demand(Box{value:4}),demand(Some("ok")))
part 2 = if true { Some(6)! } else { 0 }`, run(answers(tuple(int(4),text('ok')),int(6)))),
        project('Core02', 'a failed standard unwrap points to the postfix expression',
            'let missing: Option<Int> = None\npart 1 = missing!', run(errRun('requirement', at(2)))),
        project('Sequence01', 'a project-defined indexed sequence receives the library indices method',
            `type Batch<T> = { values:Array<T> }
extension fn len(self:Batch<_>) { self.values.len() }
extension fn at(self:Batch<_>, i:Int) { self.values[i] }
extension fn iter(self:Batch<_>) { self.values.iter() }
let batch = Batch{values:[5,8,13]}
part 1=collect { for i in batch.indices() { yield batch[i] } }
part 2=collect { for i in "🦀λ".indices() { yield i } }
part 3=collect { for i in [1].indices() { yield i } }`,
            run(answers(ints(5,8,13),ints(0,1),ints(0)))),
        staticCase('Sequence02', 'integer-keyed maps iterate entries and index values',
            'let m:Map<Int,Int>={}\npart 1=m.indices()', 'type', at(2)),
        staticCase('Core03', 'dense indices exclude maps', 'let m: Map<Text,Int> = {}\npart 1=m.indices()', 'type', at(2)),
        project('Pattern01', 'the pattern form and former keyword as a binding',
            'let grammar: Pattern<Int> = pattern { int; }\npart 1 = "42".parse { grammar }',
            run(answers(int(42)))),
        staticCase('Pattern02', 'old recognizer declaration requires migration',
            'let p = grammar { int; }', 'syntax', at(1)),
        project('Pattern03', 'a value named pattern coexists with the imported brace form',
            `fn pattern(n:Int) { n + 1 }
let p = pattern { n=int => pattern(n); }
part 1 = (pattern(3), "08".parse { p })`, run(answers(tuple(int(4), int(9))))),
        project('E26', 'fields and functions can share an extension spelling', `let object = { len: 4, map: { x => x + 1 } }
part 1 = object.len
part 2 = object.map(6)`, run(answers(int(4),int(7)))),
        project('E27', 'prelude search name can be shadowed', 'fn bfs(a,b) { a + b }\npart 1 = bfs(1,2)', run(answers(int(3)))),
        project('E28', 'aliased search accepts callbacks that update captured state', `var expanded = 0
let moves = { n => expanded += 1; [edge(n + 1, cost: 1)] }
let search = dijkstra
part 1 = search(0, moves, { n => n == 1 }).cost
part 2 = expanded`, run(answers(int(1),int(1)))),
        staticCase('E29', 'mutating method bound through immutable receiver', `let xs = [1]
let append = xs.push
append(2)
part 1 = xs`, 'type'),
        project('E30', 'bound mutating method evaluates its place once', `var calls = 0
fn key() { calls += 1; "a" }
var lists: Map<Text, List<Int>> = {}
lists["a"] = [1]
let append = lists[key()].push
append(2)
append(3)
part 1 = lists["a"]
part 2 = calls`, run(answers(list(int(1),int(2),int(3)),int(1)))),
        project('E31', 'closure captures the binding visible at declaration', `let x = 1
fn f() {
    let read = { () => x }
    let x = "shadow"
    read() + 1
}
part 1 = f()`, run(answers(int(2)))),
        staticCase('E32', 'inapplicable library operation points to caller', 'part 1 = 1.len()', 'type', at(1)),
        project('E33', 'seeded fold visits the snapshot in order and returns the final state', `var calls = 0
var digits = [1, 2, 3]
fn append_digit(state, digit) {
    calls += 1
    digits.push(9)
    state * 10 + digit
}
let empty: List<Int> = []
part 1 = empty.fold(7, append_digit)
part 2 = calls
part 3 = digits.fold(4, append_digit)
part 4 = calls
part 5 = digits.len()
part 6 = (5..8).fold(0, { (s, n) => s * 10 + n })
part 7 = "aλa".fold(0, { (s, ch) => s + (if ch == 'λ' { 1 } else { 0 }) })
part 8 = set([3, 1, 3, 2]).fold(0, { (s, n) => s * 10 + n })
var pairs: Map<Text, Int> = {}
pairs["b"] = 7
pairs["a"] = 4
fn append_value(state, (_, value)) { state * 10 + value }
part 9 = pairs.fold(0, append_value)`, run(answers(...[7, 0, 4123, 3, 6, 567, 1, 312, 74].map(int)))),
        project('E34', 'fold propagates the first callback failure', `fn step(s, x) {
    if x == 0 { fail("reached a later item") }
    s div (2 - x)
}
part 1 = [1, 2, 0].fold(12, step)`, run(errRun('arithmetic', at(3)))),
        staticCase('E35', 'fold callback result must match the seed', 'part 1 = [1].fold(0, { (s, x) => true })', 'type', at(1)),
        staticCase('E36', 'fold callback takes two arguments', 'part 1 = [1].fold(0, { s => s })', 'type', at(1)),
        project('Labels01', 'public labels, positional values and left-to-right evaluation', `var calls = 0
fn next() { calls += 1
    calls }
fn digits(hundreds, tens, ones) { hundreds * 100 + tens * 10 + ones }
fn pair((a,b)) { a+b }
let f = digits
part 1 = digits(next(), tens: next(), ones: next())
part 2 = f(4, 5, 6)
part 3 = pair((7, 8))
part 4 = calls`, run(answers(int(123), int(456), int(15), int(3)))),
        project('Labels02', 'bare names support positional and named calls', 'fn f(n) { n }\npart 1 = f(3)\npart 2 = f(n: 4)', run(answers(int(3), int(4)))),
        staticCase('Labels03', 'separate call labels and local names are rejected', 'fn f(first n) { n }', 'syntax', at(1)),
        project('Labels04', 'reordered labels preserve expression evaluation order', `var n = 0
fn next() { n += 1; n }
fn f(a, b) { a * 10 + b }
part 1 = f(b: next(), a: next())
part 2 = n`, run(answers(int(21), int(2)))),
        staticCase('Labels05', 'function values take positional arguments', 'fn f(n) { n }\nlet g = f\npart 1 = g(n: 1)', 'type', at(3)),
        staticCase('Labels06', 'duplicate names point to the second declaration', 'fn f(first,\n first) { first }', 'syntax', at(2)),
        staticCase('Labels07', 'positional-only prefixes are rejected', 'fn f(_ x) { x }', 'syntax', at(1)),
        staticCase('Labels08', 'positional arguments cannot follow named arguments', 'fn f(a, b) { a+b }\npart 1 = f(b: 3, 4)', 'type', at(2)),
        staticCase('Labels09', 'a parameter cannot be filled twice', 'fn f(a, b) { a+b }\npart 1 = f(3, a: 4, b: 5)', 'type', at(2)),
        project('Labels10', 'tuple unpacking works on function values', `fn pair(a, b) { a * 10 + b }
let call = pair
let pair_args = (4, 5)
part 1 = call(..pair_args)`, run(answers(int(45)))),
        project('Labels11', 'unpack a record with extra fields after a positional argument', `fn digits(a, b, c) { a * 100 + b * 10 + c }
var count = 0
fn tick() { count += 1; count }
part 1 = digits(tick(), ..{ c: tick(), b: tick(), extra: tick() })
part 2 = count`, run(answers(int(132), int(4)))),
        staticCase('Labels12', 'extra record fields require full overlap with remaining required arguments', 'fn f(a, b) { a+b }\npart 1 = f(..{ a: 3, extra: 2 }, b: 4)', 'type', at(2)),
        staticCase('Labels13', 'record unpacking requires a declaration', 'fn f(a) { a }\nlet g = f\npart 1 = g(..{ a: 3 })', 'type', at(3)),
        project('Labels14', 'defaults evaluate once at the declaration and allow extra record fields', `var count = 0
fn tick() { count += 1; count }
fn f(a, b: Int = tick()) { a * 10 + b }
part 1 = f(2)
part 2 = f(..{ a: 3, extra: true })
part 3 = f(b: 5, a: 4)
part 4 = count`, run(answers(int(21), int(31), int(45), int(1)))),
        staticCase('Labels15', 'function aliases drop defaults', 'fn f(a: Int = 3) { a }\nlet g = f\npart 1 = g()', 'type', at(3)),
        project('Labels16', 'methods use the same named and default argument rules', `type Score = { total: Int }
extension fn score(self: Score, a, b: Int = 2) { self.total * 100 + a * 10 + b }
let game = Score { total: 3 }
let method = game.score
part 1 = game.score(4)
part 2 = game.score(b: 5, a: 4)
part 3 = method(..(4, 6))`, run(answers(int(342), int(345), int(346)))),
        project('Labels17', 'canonical standard extension labels may be reordered', `part 1 = [1, 3, 2].sort(first: 2, key: { 0 - $0 })`,
            run(answers(list(int(3), int(2))))),
        {
            id: 'Labels18',
            title: 're-exported declarations keep names and defaults',
            runs: [run(answers(int(27), int(43)))],
            files: {
                'main.rl': `import { calculate } from "public.rl"
part 1 = calculate(b: 7, a: 2)
part 2 = calculate(..{ a: 4, extra: false })`,
                'public.rl': 'export import { calculate } from "private.rl"',
                'private.rl': 'export fn calculate(a: Int, b: Int = 3) { a * 10 + b }',
            },
        },
        project('Labels19', 'default closures receive call-time values explicitly', `fn endpoint(start: Int, end: fn(Int) -> Int = { $0 + 1 }) { end(start) }
part 1 = endpoint(30)
part 2 = endpoint(40)`, run(answers(int(31), int(41)))),
        project('Labels20', 'defaults initialize separately each time a nested declaration executes', `fn run(start: Int) {
    fn next(end: Int = start + 1) { end }
    next()
}
part 1 = run(2)
part 2 = run(3)`, run(answers(int(3), int(4)))),
        project('Labels21', 'library parameter names work with positionals, labels and record unpacking', `let xs = [3, 1, 2]
let descending_key = { 0 - $0 }
let ordering = order { ascending descending_key }
part 1 = xs.map(transform: { $0 + 1 })
part 2 = xs.sort(descending_key)
part 3 = xs.sort(key: descending_key)
part 4 = xs.sort(first: 2)
part 5 = xs.rank(ordering: ordering)
part 6 = xs.rank(ordering)
part 7 = xs.fold(..{ step: { $0 + $1 }, seed: 0 })`,
            run(answers(ints(4,2,3), ints(3,2,1), ints(3,2,1), ints(1,2), ints(3,2,1), ints(3,2,1), int(6)))),
        project('Labels22', 'shortened overloads use canonical slots through direct calls and structural witnesses', `type Box = { n: Int }
extension fn digits(self: Box, a: Int, b: Int, c: Int) { a * 100 + b * 10 + c }
extension fn digits(self: Box, a: Int, c: Int) { a * 100 + self.n * 10 + c }
fn via_position(x) { x.digits(2, c: 3) }
fn via_name(x) { x.digits(c: 4, a: 3) }
let box = Box { n: 9 }
part 1 = box.digits(1, c: 2)
part 2 = box.digits(c: 3, a: 2)
part 3 = box.digits(..{ c: 4, a: 3 })
part 4 = via_position(box)
part 5 = via_name(box)
part 6 = box.digits(..(1, 2, 3))`, run(answers(int(192), int(293), int(394), int(293), int(394), int(123)))),
        project('Labels23', 'wildcards and destructured parameters still accept positional arguments', `fn sum(_, (x, y), scale = 1) { (x + y) * scale }
part 1 = sum(0, (2, 3), scale: 2)`, run(answers(int(10)))),
        staticCase('Labels24', 'destructuring does not expose nested names as parameters', 'fn f((a, b)) { a+b }\npart 1 = f(a: 1, b: 2)', 'type', at(2)),
        project('Order01', 'counter lookup and stable frequency ranking', `let counts = counter([7, 2, 9, 2, 7, 9, 2, 4])
part 1 = counts[2]
part 2 = counts[99]
part 3 = counts.items()
part 4 = counts.most_common()
part 5 = counts.most_common(2)
part 6 = counts.most_common(0)
part 7 = counts.least_common(2)
part 8 = counts.least_common(0)
part 9 = counts.least_common(10)`, run(answers(int(3), int(0),
            intPairs([7, 2], [2, 3], [9, 2], [4, 1]),
            intPairs([2, 3], [7, 2], [9, 2], [4, 1]),
            intPairs([2, 3], [7, 2]), list(),
            intPairs([4, 1], [7, 2]), list(),
            intPairs([4, 1], [7, 2], [9, 2], [2, 3])))),
        project('Order02', 'identity sort with optional prefix preserves input', `var xs = [5, -2, 9, -2, 1]
part 1 = xs.sort()
part 2 = xs.sort(first: 2)
part 3 = xs.sort(first: 0)
part 4 = xs.sort(first: 99999999999999999999999999)
part 5 = xs`, run(answers(ints(-2, -2, 1, 5, 9), ints(-2, -2), list(),
            ints(-2, -2, 1, 5, 9), ints(5, -2, 9, -2, 1)))),
        project('Order03', 'keyed sort with or without a limit', `let pairs = [(4, 8), (1, 7), (3, 7), (6, 8), (9, 7)]
let by_second = match { (_, n) => n; }
part 1 = pairs.sort(key: by_second, first: 2)
part 2 = pairs.sort(key: by_second)`, run(answers(
            intPairs([1,7], [3,7]), intPairs([1,7], [3,7], [9,7], [4,8], [6,8])))),
        project('Order04', 'Char and Text keys use scalar ordering', `let words = ["🙂z", "λ", "🙂a", "𐀀", "Ａ"]
part 1 = words.sort()
part 2 = words.sort(key: { word => word[0] })
part 3 = words.sort(key: { word => word[0] }, first: 4)`, run(answers(
            list(...['λ','Ａ','𐀀','🙂a','🙂z'].map(text)),
            list(...['λ','Ａ','𐀀','🙂z','🙂a'].map(text)),
            list(...['λ','Ａ','𐀀','🙂z'].map(text))))),
        project('Order05', 'zero skips sort keys and positive prefixes visit the snapshot once', `var xs = [5, 2, 8, 3]
var seen: List<Int> = []
fn by_parity(n: Int) {
    seen.push(n)
    xs.push(11)
    n % 2
}
part 1 = xs.sort(key: by_parity, first: 0)
part 2 = seen
part 3 = xs.sort(key: by_parity, first: 2)
part 4 = seen
part 5 = xs`, run(answers(list(), list(), ints(2,8), ints(5,2,8,3), ints(5,2,8,3,11,11,11,11)))),
        project('Order06', 'negative sort limit fails fast', 'part 1 = [1,2].sort(first: -1)', run(errRun('requirement'))),
        staticCase('Order07', 'keyed sort rejects unorderable keys', 'part 1 = [3,2].sort(key: { n => [n] })', 'type', at(1)),
        staticCase('Order08', 'sort limit must be Int', 'part 1 = [3,2].sort(first: "2")', 'type', at(1)),
        project('Order09', 'record function named sort remains callable', `let data = { sort: { n => n + 4 } }
part 1 = data.sort(6)`, run(answers(int(10)))),
        project('Order10', 'counter lookup keeps ordinary maps strict', `let cs = counter([1,2])
let d: Map<Int,Int> = {}
part 1 = cs[3]
part 2 = d[3]`, run(errRun('key', at(4)))),
        staticCase('Order11', 'identity sort rejects unorderable elements', 'part 1 = [[1],[2]].sort()', 'type', at(1)),
        await example('Order13', 'signal-ranking',
            run(answers(int(8), int(-2)), {'readings.txt':'9\n-1\n9\n-1\n2\n2\n'})),
        project('Order14', 'negative frequency limit fails fast',
            'part 1 = counter([2,3]).most_common(-1)', run(errRun('requirement'))),
        staticCase('Order15', 'the first positional sort argument must be a key function',
            'part 1 = [9,8,7].sort(2)', 'type', at(1)),
        project('Order16', 'bound sort keeps its canonical positional call form',
            'let order = [1,4,8].sort\npart 1 = order({ n => -n }, 2)', run(answers(ints(8,4)))),
        staticCase('Order17', 'counter subscripts reject writes even through a var',
            'var counts = counter([1])\ncounts[1] = 7', 'type', at(2)),
        staticCase('Order18', 'counter subscripts reject compound writes',
            'var counts = counter([1])\ncounts[1] += 1', 'type', at(2)),
        staticCase('Order19', 'counter subscripts cannot override the zero fallback',
            'part 1 = counter([1])[9, default: 7]', 'type', at(1)),
    ];
}
