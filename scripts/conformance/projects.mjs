// Each observation is an independent oracle. Fixtures with multiple inputs compile once.
import {readFile, readdir} from 'node:fs/promises';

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

export async function projects() {
    return [
        await example('C01/C14/C17', 'depths',
            run(answers(int(0), int(0)), {'depths.txt': '7\r\n'}),
            run(answers(int(3), int(1)), {'depths.txt': '1\n2\n3\n4\n'})),
        await example('C02/C17', 'assembly'),
        await example('C03/C17', 'maze'),
        await example('Docs01', 'beacon-tape',
            run(answers(int(24), int(2)), {'tape.txt': 'pulse(-4)quiet()#pulse(22)listen()pulse(+6)'})),
        await example('Docs02', 'paper-folds',
            run(answers(int(1), int(1)), {'sheet.txt': '1,0\n3,0\nfold x=2\n'}),
            run(errRun('match'), {'sheet.txt': '1,0\nfold z=2\n'})),
        await example('Docs03', 'signal-marker',
            run(answers(int(4), int(7)), {'signal.txt': 'abcdefg\n'}),
            run(errRun('requirement'), {'signal.txt': 'aaaaaaa\n'})),
        await example('Docs04', 'tide-crossing',
            run(answers(int(4), int(4)), {'causeway.txt': '..~..\n'})),
        await example('Docs05', 'dial-rotations',
            run(answers(int(0), int(0)), input('')),
            run(answers(int(4), int(22)), input('L50\nL1000\nR1000\nL1\nR1\n')),
            run(answers(int(2), int(2)), input('R50\r\nL0\r\nR101\r\n'))),
        project('C04', 'floor division and exact integers', `part 1 = 9223372036854775807 + 1
part 2 = -1 div 5
part 3 = -1 % 5
part 4 = 1 div -5
part 5 = 1 % -5
part 6 = 123456789012345678901234567890 * 98765432109876543210`, run(answers(
            int('9223372036854775808'), int(-1), int(4), int(-1), int(-4),
            int(123456789012345678901234567890n * 98765432109876543210n)))),
        project('C05', 'whole point grammar and error suffixes', `let point = grammar { x=int "," y=int; }
part 1 = #resource("input.txt").parse { point }`,
            run(answers(record({x: int(1), y: int(2)})), input('01,2')),
            run(errRun('parse', at(2), inputAt([1,2], [1,3])), input('1.2oops')),
            run(errRun('parse', at(2), inputAt([1,4], [1,8])), input('1,2oops'))),
        project('C06', 'ordered and partial match', `let point = grammar { int "," int; }
let value = #resource("input.txt").parse { point }
part 1 = match value {
    (0, _) => 1;
    (_, 0) => 2;
}`, run(answers(int(1)), input('0,0')), run(answers(int(2)), input('3,0')),
            run(errRun('match', at(3)), input('1,2'))),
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
let current = () => value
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
        project('C15', 'scalar columns after CRLF and a non-BMP character', `let prefixed = grammar { "🙂" int; }
part 1 = #resource("input.txt").parse { lines { prefixed } }`,
            run(answers(list(int(2), int(8))), input('🙂2\r\n🙂8\r\n')),
            run(errRun('parse', at(2), inputAt([2,2], [2,3])), input('🙂2\r\n🙂x'))),
        project('C16', 'whole selection versus committed prefix', `let ab = grammar { "a" => 1; "ab" => 2; }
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
        project('E05', 'read-only callbacks and deterministic short circuit', `let bad = x => fail("short circuit")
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
        project('E07', 'immutable syntactic functions generalize across calls', `let id = x => x
part 1 = (id(4), id("four"))`, run(answers(tuple(int(4),text('four'))))),
        staticCase('E08', 'unconstrained empty collection', 'let empty = []', 'type'),
        staticCase('E09', 'comparison chain', 'part 1 = 0 < 1 < 2', 'syntax', at(1)),
        staticCase('E10', 'mandatory match clause terminator', 'part 1 = match 1 { n => n }', 'syntax', at(1)),
        staticCase('E11', 'mandatory grammar clause terminator', 'let g = grammar { int }', 'syntax', at(1)),
        staticCase('E12', 'immutable root of nested place', 'let xs = [[1]]\nxs[0][0] = 0', 'type', at(2)),
        staticCase('E13', 'unprintable part', 'part 1 = x => x', 'type'),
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
            runs: [run(answers(int(5)), {'lib/data.txt':'05', 'data.txt':'-99'})],
        },
        staticCase('E18', 'unknown import', 'import { missing } from "./a.rl"', 'module', undefined, {'a.rl':'export let x = 1'}),
        staticCase('E19', 'parts permitted only in entry', 'import { x } from "./a.rl"', 'module', undefined, {'a.rl':'export let x = 1\npart 1 = x'}),
        staticCase('E20', 'type checking covers dead branches', 'part 1 = if true { 7 } else { missing }', 'type', at(1)),
        project('E21', 'resource-independent input values and canonical part labels', `part 009 = 0001_002
part 3 = '🙂'`, run({parts: [{label:'9',value:int(1002)},{label:'3',value:{Char:'🙂'}}]})),
        project('E22', 'zero-cost graph edge fails', `let moves = n => [edge(n + 1, cost: 0)]
let result = dijkstra(0, moves, goal: n => n == 1)
part 1 = result.cost`, run(errRun('requirement'))),
        staticCase('E23', 'project cannot declare extensions', 'extension fn add_one(self: Int) { self + 1 }', 'type'),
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
            {Unit:null}, {Set:[int(2),int(1)]}, {Map:[[text('b'),int(1)],[text('a'),int(4)]]},
            {Grid:[[int(1),int(2)]]}, {Record:{type:'main.rl::Point',fields:{x:int(3)}}},
            {Variant:{type:'main.rl::Choice',tag:'Item',args:[text('ok')]}},{Range:['1','3']}))),
        {
            id: 'E25', title: 'caller-supplied multi-file library source',
            files: {'main.rl':'part 1 = 20.double()'},
            library: {
                'std/prelude.rl':'import { multiplier } from "./numbers.rl"\nexport extension fn double(self: Int) { self * multiplier }',
                'std/numbers.rl':'export let multiplier = 2',
            }, runs:[run(answers(int(40)))],
        },
        project('E26', 'fields and functions can share an extension spelling', `let object = { len: 4, map: x => x + 1 }
part 1 = object.len
part 2 = object.map(6)`, run(answers(int(4),int(7)))),
        project('E27', 'prelude search name can be shadowed', 'fn bfs(a,b) { a + b }\npart 1 = bfs(1,2)', run(answers(int(3)))),
        staticCase('E28', 'aliased search retains callback effect checks', `var expanded = 0
let moves = n => { expanded += 1; [edge(n + 1, cost: 1)] }
let search = dijkstra
part 1 = search(0, moves, goal: n => n == 1).cost`, 'effect'),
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
    let read = () => x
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
part 6 = (5..8).fold(0, (s, n) => s * 10 + n)
part 7 = "aλa".fold(0, (s, ch) => s + (if ch == 'λ' { 1 } else { 0 }))
part 8 = set([3, 1, 3, 2]).fold(0, (s, n) => s * 10 + n)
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
        staticCase('E35', 'fold callback result must match the seed', 'part 1 = [1].fold(0, (s, x) => true)', 'type', at(1)),
        staticCase('E36', 'fold callback takes two arguments', 'part 1 = [1].fold(0, s => s)', 'type', at(1)),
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
        project('Order03', 'key sort accepts labeled and positional callback forms', `let pairs = [(4, 8), (1, 7), (3, 7), (6, 8), (9, 7)]
let by_second = match { (_, n) => n; }
part 1 = pairs.sort(key: by_second, first: 2)
part 2 = pairs.sort(by_second, 2)
part 3 = pairs.sort(key: by_second)
part 4 = pairs.sort(by_second)`, run(answers(
            intPairs([1,7],[3,7]), intPairs([1,7],[3,7]),
            intPairs([1,7],[3,7],[9,7],[4,8],[6,8]),
            intPairs([1,7],[3,7],[9,7],[4,8],[6,8])))),
        project('Order04', 'Char and Text keys use scalar ordering', `let words = ["🙂z", "λ", "🙂a", "𐀀", "Ａ"]
part 1 = words.sort()
part 2 = words.sort(key: word => word[0])
part 3 = words.sort(key: word => word[0], first: 4)`, run(answers(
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
        staticCase('Order07', 'keyed sort rejects unorderable keys', 'part 1 = [3,2].sort(key: n => [n])', 'type', at(1)),
        staticCase('Order08', 'sort limit must be Int', 'part 1 = [3,2].sort(first: "2")', 'type', at(1)),
        project('Order09', 'record function named sort remains callable', `let data = { sort: n => n + 4 }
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
        staticCase('Order15', 'unlabeled single argument supplies the sort key',
            'part 1 = [9,8,7].sort(2)', 'type', at(1)),
        project('Order16', 'bound sort keeps its canonical positional call form',
            'let order = [1,4,8].sort\npart 1 = order(n => -n, 2)', run(answers(ints(8,4)))),
        staticCase('Order17', 'counter subscripts reject writes even through a var',
            'var counts = counter([1])\ncounts[1] = 7', 'type', at(2)),
        staticCase('Order18', 'counter subscripts reject compound writes',
            'var counts = counter([1])\ncounts[1] += 1', 'type', at(2)),
        staticCase('Order19', 'counter subscripts cannot override the zero fallback',
            'part 1 = counter([1])[9, default: 7]', 'type', at(1)),
    ];
}
