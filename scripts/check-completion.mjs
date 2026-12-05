import {readLibrary} from './stdlib.mjs';
import assert from 'node:assert/strict';
import {vscodeGrammar} from './vscode-grammar.mjs';
import {highlight, highlightVocabulary} from '../site/highlight.mjs';
import {completions, fragmentTargets, libraryCompletions, moduleImports} from '../ide/completion.mjs';

const standard = await readLibrary();
const library = libraryCompletions({...standard, 'std/other.rl': 'export fn hidden_helper() { 1 }'});
const resources = {'input.txt': '', 'data/readings.txt': '', 'data/part"2".txt': ''};

// | marks the caret in a partially written source file.
function query(marked, options = {}) {
    const caret = marked.indexOf('|');
    assert.notEqual(caret, -1);
    const source = marked.slice(0, caret) + marked.slice(caret + 1);
    return completions({source, caret, path: 'main.rl', resources, library, explicit: true, ...options});
}
function names(marked, options) { return query(marked, options)?.items.map(item => item.name) ?? []; }
function insert(marked, name, options) {
    const result = query(marked, options);
    const item = result.items.find(item => item.name === name);
    assert.ok(item, `Missing ${name} at ${marked}`);
    const source = marked.replace('|', '');
    const edited = source.slice(0, result.from) + item.insert + source.slice(result.to);
    const pos = result.from + item.cursor;
    return edited.slice(0, pos) + '|' + edited.slice(pos);
}

assert.equal(insert('syntax repeat(value) { count=expr => value; }\nx.rep|', 'repeat'), 'syntax repeat(value) { count=expr => value; }\nx.repeat { | }');
assert.ok(names('syntax buy(receipt) { x=expr => rece|').includes('receipt'));
assert.ok(names('syntax cap [expr] { "with" x=expr => { n => n + x }; }\ncap 2 { wi|').includes('with'));
assert.ok(names('syntax tariff { rows=many { "band" size=expr "at" price=expr ";" => price; } => rows; }\ntariff { band 2 a|').includes('at'));
assert.ok(!names('sca|').includes('scan'));
assert.equal(insert('ord|', 'order'), 'order { | }');
assert.equal(query('xs.ran|').items[0].label, 'rank(ordering:, first?:)');
assert.equal(insert('matc|', 'matching'), 'matching { | }');
assert.equal(insert('syntax pair { x=expr => x; }\npai|', 'pair'), 'syntax pair { x=expr => x; }\npair { | }');
assert.ok(names('conc|').includes('concept'));
assert.ok(!names('constra|').includes('constraint'));
assert.ok(names('concept Measured { len() -> Int }\nfn size(xs: Measu|').includes('Measured'));
assert.ok(names('Itera|').includes('Iterable'));
const windowItems = query('xs.wi|', {explicit: false}).items;
assert.equal(query('xs.cart|').items[0].label, 'cartesian(repeat:)');
assert.ok(!names('xs.prod|').includes('product'));
for (const [source, expected] of [['screen |', 'screen |> '], ['screen |> roll', 'screen |> roll']]) {
    const result = completions({source, caret:8, library, path:'main.rl'});
    const item = result.items.find(item => item.kind === 'operator');
    assert.equal(item.label, '|>');
    assert.equal(source.slice(0, result.from) + item.insert + source.slice(result.to), expected);
}
const windows = windowItems.find(item => item.name === 'windows');
assert.ok(windowItems.some(item => item.name === 'windows_view'));
assert.equal(windows.label, 'windows(k:)');
assert.equal(windows.kind, 'method');
assert.equal(query('turns.fo|', {explicit: false}).items[0].label, 'fold(seed:, step:)');
assert.equal(query('xs.sor|').items[0].label, 'sort(key?:, first?:)');
assert.equal(query('c.most_|').items[0].label, 'most_common(n?:)');
assert.equal(query('c.least_|').items[0].label, 'least_common(n?:)');
assert.equal(query('counte|').items[0].label, 'counter(xs:)');
assert.equal(insert('xs.wi| + 1', 'windows'), 'xs.windows(|) + 1');
assert.equal(insert('xs.wi|nd(3) + 2', 'windows'), 'xs.windows|(3) + 2');
assert.equal(insert('xs.le|', 'len'), 'xs.len()|');
assert.equal(insert('raw.par|', 'parse'), 'raw.parse { | }');
assert.equal(insert('xs.ma| { x => x }', 'map'), 'xs.map| { x => x }');
assert.ok(names('xs.|', {explicit: false}).includes('filter'));
assert.ok(!names('xs.|').includes('dijkstra'));
assert.ok(!names('ear|').includes('earlier')); // private fn in prelude
assert.ok(!names('hidden_|').includes('hidden_helper'));
const plainMap = query('ma|').items.find(item => item.name === 'map');
assert.equal(plainMap.label, 'map()');
assert.equal(plainMap.kind, 'function');
assert.equal(query('xs.ma|').items.find(item => item.name === 'map').label, 'map(transform:)');

assert.equal(insert('#resource("in|', 'input.txt'), '#resource("input.txt")|');
assert.equal(insert('#resource("in|").parse { int }', 'input.txt'), '#resource("input.txt|").parse { int }');
assert.equal(insert('#resource("in|) + 1', 'input.txt'), '#resource("input.txt"|) + 1');
assert.equal(insert('#resource("./da|")', 'data/readings.txt'), '#resource("./data/readings.txt|")');
assert.equal(insert('#resource("|")', '../input.txt', {path:'lib/read.rl'}), '#resource("../input.txt|")');
assert.equal(insert('#resource("da|")', 'data/part"2".txt'), '#resource("data/part\\"2\\".txt|")');

assert.deepEqual(moduleImports(String.raw`import { score } from "./a\"\u{3bb}.rl"`),
    [{path:'./a"λ.rl', names:['score']}]);
const imports = {sources: {...standard, 'main.rl':'', 'lib/nested.rl':'', 'lib/local.rl':''}, path:'lib/nested.rl'};
assert.equal(insert('import { bfs } from "std/graph/b|', 'std/graph/bfs.rl', imports),
    'import { bfs } from "std/graph/bfs.rl"|');
assert.equal(insert('export import { Grid } from "std/grid/g|rid.rl"', 'std/grid/grid.rl', imports),
    'export import { Grid } from "std/grid/grid.rl|"');
assert.equal(insert('import { x } from "./lo|', 'local.rl', imports), 'import { x } from "./local.rl"|');
assert.equal(insert('import { x } from "../ma|', '../main.rl', imports), 'import { x } from "../main.rl"|');
assert.deepEqual(names('import { x } from "./|', imports), ['local.rl']);
assert.deepEqual(names('import { x } from "std/core/intr|', imports), []);
assert.deepEqual(names('import { x } from "std/core/intr|', {...imports, path:'std/collections/set.rl'}), []);
assert.ok(names('import { x } from "std/core/intr|', {...imports, path:'std/core/access.rl'}).includes('std/core/intrinsics.rl'));
assert.ok(names('import { words_by } from "std/patterns/to|', imports).includes('std/patterns/tokens.rl'));
assert.ok(names('import { PatternInput } from "std/core/pattern.rl"\nlet cursor: PatternI|',
    {sources:standard}).includes('PatternInput'));
assert.ok(names('import { Text } from "std/core/te|', imports).includes('std/core/text.rl'));
assert.deepEqual(names('let text = "std/graph/|', imports), []);
assert.deepEqual(names('// import { bfs } from "std/graph/|', imports), []);

assert.deepEqual(names('// #resource("in|'), []);
assert.deepEqual(names('let unused = "some // win|'), []);
assert.deepEqual(names('let c = \'w|\''), []);
assert.deepEqual(names('let s = "\\"pattern\\" wi|'), []);

assert.equal(query('fn take(xs, first: Int) { first }\nta|').items[0].label, 'take(xs:, first:)');
assert.equal(insert('fn take(xs, first = 1) { first }\ntake([], fi|)', 'first'), 'fn take(xs, first = 1) { first }\ntake([], first: |)');
assert.equal(query('fn split((a, b), _, size = 1) { a }\nspl|').items[0].label, 'split((a,b), _, size:)');
assert.equal(insert('xs.map(tra|)', 'transform'), 'xs.map(transform: |)');
assert.ok(names('fn take(xs, first: Int) { fi|').includes('first'));
const locals = 'import { score } from "./score.rl"\nlet readings = [1]\nfn count(start: Int) {\nfor item in readings {\nlet tmp = item\n}\n';
assert.ok(names(locals + 'sc|').includes('score'));
assert.ok(names(locals + 'st|').includes('start'));
assert.ok(!names(locals + 'tm|').includes('tmp'));
assert.ok(!names(locals + 'it|').includes('item'));
assert.ok(!names(locals + '}\nst|').includes('start'));
assert.ok(names('for case Some(value) in values { va|').includes('value'));
assert.ok(names('let grammophone = 2\nlet g = pattern { li|').includes('lines'));
assert.equal(insert('syntax csv { field=text_pattern => field; }\nlet g = pattern { cs|', 'csv'), 'syntax csv { field=text_pattern => field; }\nlet g = pattern { csv { | }');
assert.equal(insert('let g = pattern { se|', 'sep'), 'let g = pattern { sep(|) {  }');
assert.ok(!names('let g = pattern { di|').includes('dijkstra'));

const capture = 'let point = pattern { x=int "," y=int; }\nlet p = "01,2".parse { point }\n';
assert.deepEqual(names(capture+'p.|', {explicit:false}), ['x','y']);
assert.deepEqual(names(capture+'p.pu|', {explicit:false}), []);
assert.ok(names(capture+'p.pu|', {explicit:true}).includes('push'));
for (const name of ['x', 'y']) assert.ok(query(capture+'p.|').items.some(item => item.name === name && item.kind === 'field'));
assert.equal(insert(capture+'p.x|', 'x'), capture+'p.x|');
const annotated = 'type Station = { name: Text, rank: Int }\nlet station: Station = first\n';
assert.ok(query(annotated+'station.na|').items.some(item => item.name === 'name' && item.kind === 'field'));
const derived = capture.replace('let p =','let q =').replace('parse { point }\n', 'parse { point }.x\n');
assert.ok(!names(derived+'q.|').includes('y'));
assert.ok(!names('let point = pattern { n=int => n; }\nlet p = t.parse { point }\np.|').includes('n'));
assert.ok(names('let f = { x => x|').includes('x'));
assert.ok(!names('let f = { x => x + 1 }\npart 1 = x|').includes('x'));
assert.ok(names('let f = { (x, y) => let a = 2\n x|').includes('x'));
assert.ok(names('let f = pattern { value=int => va|').includes('value'));
assert.ok(names(capture+'let f = match { point(pos) => pos.|').includes('x'));
assert.ok(!names('let f = match { Some(secret) => secret; _ => se|').includes('secret'));

assert.ok(names('if case Some(payload) = source { pay|').includes('payload'));
assert.ok(!names('if case Some(payload) = source {} else { pay|').includes('payload'));
assert.ok(!names('if case Some(payload) = f({x: pay|').includes('payload'));
assert.ok(names('if case Some(payload) = f({x: 1}) { pay|').includes('payload'));
assert.ok(names('while case Some(payload) = pull() { pay|').includes('payload'));
assert.ok(names('data.select { Some(payload) where pay|').includes('payload'));
assert.ok(names('data.select { Some(payload) where payload > 3 => pay|').includes('payload'));

assert.equal(insert('readings.sel|', 'select'), 'readings.select { | }');
assert.equal(insert('order { des|', 'descending'), 'order { descending|');
assert.ok(!names('des|').includes('descending'));
assert.equal(insert('syntax choose { "prefer" x=expr => x; }\nchoose { pre|', 'prefer'),
    'syntax choose { "prefer" x=expr => x; }\nchoose { prefer|');
assert.equal(insert('xs.sort(fi|)', 'first'), 'xs.sort(first: |)');
assert.equal(insert('fn sub(a: Int, b: Int) { a - b }\nsub(b: 2, a|)', 'a'),
    'fn sub(a: Int, b: Int) { a - b }\nsub(b: 2, a: |)');
assert.equal(insert('fn sub(a: Int, b: Int) { a - b }\nsub(1, b|)', 'b'),
    'fn sub(a: Int, b: Int) { a - b }\nsub(1, b: |)');
assert.equal(insert('xs.sort(fi|rst: 2)', 'first'), 'xs.sort(first|: 2)');
assert.ok(!names('xs.sort(first: 2, fi|)').includes('first'));
assert.ok(!names('xs.sort(key: fi|)').includes('first'));
assert.equal(insert('dijkstra(start, moves, go|)', 'goal'), 'dijkstra(start, moves, goal: |)');
assert.equal(insert('xs.sort(key: f({x: 1}, 2), fi|)', 'first'), 'xs.sort(key: f({x: 1}, 2), first: |)');
const method = 'type Bag = { n: Int }\nextension fn scale(self: Bag, by: Int) { self.n * by }\n';
assert.equal(query(method + 'b.sca|').items[0].label, 'scale(by:)');
assert.ok(!names(method + 'sca|').includes('scale'));
assert.equal(insert(method + 'b.scale(by|)', 'by'), method + 'b.scale(by: |)');
assert.ok(query('gra|').items.some(i => i.name === 'graph' && i.insert === 'graph {  }'));

// The six core types are available even with an empty dialect. Every other type
// must be declared and exported by the selected prelude, including storage aliases.
const core = ['Unit', 'Bool', 'Int', 'Char', 'Array', 'OrderedMap'].sort();
assert.deepEqual(query('let value: |', {library:[]}).items.filter(i => i.kind === 'type').map(i => i.name).sort(), core);
for (const name of [...core, 'Text', 'Pattern', 'Range', 'List', 'Map', 'Set', 'Graph', 'Grid']) {
    assert.equal(query('let value: ' + name + '|').items.find(i => i.name === name)?.kind, 'type', name);
}
assert.ok(!library.some(item => item.owner === 'List' || item.owner === 'Map'));
const typeExamples = [
    'export type Choice<T> = One | More(T)',
    'export type Single = Only',
    'export type Scalar = alias Int',
    'export type Values<T> = alias Array<T>',
    'export type Identity<T> = alias T',
    'export type Pair<T> = alias (T, T)',
    'export type Project<T> = alias fn(T) -> Int',
    'export type Point = alias { x: Int, y: Int }',
    'export type Coords = alias Point',
    'export syntax quoted { "export" "type" "X" "=" "Ghost" => 1; }',
    'export fn helper() { // An incomplete edit inside a block stays out of module scope.',
    '    export type Nested = Hidden',
    '}',
].join('\n');
const advertised = libraryCompletions({'types.rl':typeExamples}, 'types.rl');
assert.deepEqual(advertised.filter(i => i.kind === 'constructor').map(i => [i.name, i.owner]),
    [['One', 'Choice'], ['More', 'Choice'], ['Only', 'Single']]);
assert.ok(!advertised.some(i => ['Ghost', 'Nested', 'Hidden'].includes(i.name)));
const exportedAgain = libraryCompletions({'types.rl':typeExamples,
    'main.rl':'export import { Scalar, Single } from "./types.rl"'}, 'main.rl');
assert.deepEqual(exportedAgain.map(i => i.name).sort(), ['Only', 'Scalar', 'Single']);
assert.deepEqual(names('type Move<T> = |'), ['alias','opaque']);
assert.deepEqual(names('type Move<T>=al|'), ['alias']);
assert.equal(insert('type Identity<Value> = alias Val|', 'Value'), 'type Identity<Value> = alias Value|');
assert.ok(names('type Transform = alias f|').includes('fn'));
assert.ok(!names('type Amount = alias |').includes('Amount'));
assert.ok(!names('part 1 = al|').includes('alias'));
assert.ok(names('let alias = 1\npart 1 = al|').includes('alias'));
assert.equal(query('type Single = Only\npart 1 = On|').items[0].kind, 'constructor');
assert.deepEqual(names('type Point = alias { x: Int, y: Int }\ntype Coords = alias Point\nlet p: Coords = { x: 1, y: 2 }\np.|', {explicit:false}), ['x','y']);
assert.ok(!names('let rule: Gra|').includes('Grammar'));
assert.ok(!names('let cursor: PatternI|').includes('PatternInput'));
assert.ok(!names('import { PatternInput } from "std/core/intrinsics.rl"\nlet cursor: PatternI|',
    {sources:standard}).includes('PatternInput'));
const captureKinds = ['expr', 'ident', 'block', 'place', 'match_arm', 'text_pattern', 'match_arms', 'pattern_rules', 'many', 'statements'].sort();
assert.deepEqual(names('syntax choose { capture=|').sort(), captureKinds);
assert.deepEqual(names('syntax list { rows=many { a=|').sort(), captureKinds);
assert.deepEqual(names('syntax fragment alias = |').sort(), [...captureKinds,'clauses','contents'].sort());
assert.equal(insert('syntax fragment rules = cla|', 'clauses'), 'syntax fragment rules = clauses(|)');
assert.deepEqual(names('syntax fragment all_stmts = contents(bl|'), ['block']);
assert.deepEqual(names('syntax fragment rules = clauses(|').sort(), ['match_arm','text_pattern']);
assert.deepEqual(names('syntax choose [|'), ['expr']);
assert.equal(query('syntax repeat { body=ma|').items[0].kind, 'fragment');
assert.equal(query('let x = pattern { ma|').items.find(i => i.name === 'many').kind, 'syntax');
for (const prefix of ['exp', 'place', 'statements']) assert.ok(!names('part 1 = ' + prefix + '|').includes(prefix === 'exp' ? 'expr' : prefix));
assert.ok(!names('syntax choose { x=expr => ex|').includes('expr'));
assert.equal(insert('syntax fragment peep = expr\nsyntax foo { x=pe|', 'peep'), 'syntax fragment peep = expr\nsyntax foo { x=peep|');
assert.ok(!names('syntax fragment peep = expr\npart 1 = pe|').includes('peep'));
assert.ok(names('let statements = 1\npart 1 = sta|').includes('statements')); // A runtime name can shadow an independent fragment.
const project = {'lib/form.rl': 'export syntax fragment payload = expr\nexport type Cell<T> = { value: T }'};
const uses = 'import { payload, Cell } from "./lib/form.rl"\n';
assert.deepEqual(names(uses + 'syntax go { body=pay|', {sources:project}), ['payload']);
assert.ok(!names(uses + 'part 1 = pay|', {sources:project}).includes('payload'));
assert.equal(query(uses + 'let v: Ce|', {sources:project}).items[0].kind, 'type');
const tiny = {'std/prelude.rl': 'export import { token, choose, Bytes } from "./forms.rl"',
    'std/forms.rl': 'export syntax fragment token = __expr\nexport syntax choose { "prefer" x=token => x; }\nexport type Bytes = opaque'};
const alternate = libraryCompletions(tiny);
assert.deepEqual(names('syntax box { v=|', {library:alternate}), ['token']);
assert.ok(!names('let a: Te|', {library:alternate}).includes('Text'));
assert.ok(names('let a: By|', {library:alternate}).includes('Bytes'));
for (const name of ['match','pattern']) {
    assert.equal(query(name + '|', {library:[]}).items.some(i => i.name === name), false);
    assert.equal(query(name + '|').items.find(i => i.name === name).kind, 'syntax');
}
assert.equal(insert('patt|', 'pattern'), 'pattern { | }');
assert.deepEqual(query('matc|').items.filter(i => i.name === 'match').map(i => [i.label, i.insert, i.cursor]), [
    ['match value { … }', 'match  {  }', 6], ['match { … }', 'match {  }', 8],
]);
assert.equal(insert('matc| next(v) { Otherwise => 0; }', 'match'), 'match| next(v) { Otherwise => 0; }');
assert.equal(insert('matc| { Otherwise => 0; }', 'match'), 'match| { Otherwise => 0; }');
assert.equal(query('let pattern = 2\npart 1 = patt|', {library:[]}).items[0].kind, 'binding');
const nested = {
    'std/prelude.rl':'export import { read, choose } from "./api/names.rl"',
    'std/api/names.rl':'export import { read, choose } from "../custom/forms.rl"',
    'std/custom/forms.rl':'import { input, expr } from "./fragments.rl"\nsyntax fragment rules = clauses(input)\nexport syntax read { row=rules => row; }\nexport syntax choose [expr] { n=expr => n; }',
    'std/custom/fragments.rl':'export syntax fragment input = __pattern\nexport syntax fragment expr = __expr',
};
const nestedLibrary = libraryCompletions(nested);
assert.ok(!nestedLibrary.some(i => ['input','expr','rules'].includes(i.name)));
assert.equal(insert('cho|', 'choose', {library:nestedLibrary}), 'choose | {  }');
assert.ok(names('read { in|', {library:nestedLibrary}).includes('int'));
assert.ok(!names('pattern { in|', {library:nestedLibrary}).includes('int'));

// Exercise both shipped highlighters with the same source fragments.
const grammar = await vscodeGrammar(standard);
const color = src => highlight(src, 'rl', highlightVocabulary(library, fragmentTargets(library)));
for (const [source, token, html, scope] of [
    ['xs.select {', 'select', 'builtin', 'support.function'],
    ['order {', 'order', 'builtin', 'support.function'],
    ['matching {', 'matching', 'builtin', 'support.function'],
    ['match value {', 'match', 'builtin', 'support.function'],
    ['match {', 'match', 'builtin', 'support.function'],
    ['pattern {', 'pattern', 'builtin', 'support.function'],
    ['sum(xs)', 'sum', 'builtin', 'support.function'],
    ['concept Countable', 'concept', 'keyword', 'keyword.control'],
    ['readonly fn', 'readonly', 'keyword', 'keyword.control'],
    ['first: 2', 'first', 'parameter', 'variable.parameter'],
    ['{ $0[1] }', '$0', 'parameter', 'variable.parameter'],
]) {
    assert.ok(color(source).includes(`class="tok-${html}">${token}</span>`), source);
    const fragment = source.slice(source.indexOf(token));
    const rule = grammar.patterns.find(p => new RegExp('^(?:' + (p.match ?? p.begin) + ')').test(fragment));
    assert.equal(rule?.name ?? rule?.beginCaptures?.[1]?.name, scope + '.ravel', source);
}
assert.doesNotMatch(color('let constraint = 7'), /tok-keyword">constraint</);
const orderRule = grammar.patterns.find(p => p.endCaptures?.[1]?.name === 'keyword.other.clause.ravel' && new RegExp(p.begin).test('order {'));
assert.ok(new RegExp(orderRule.begin).test('order {'));
assert.equal(new RegExp(orderRule.end).exec('    descending f')[1], 'descending');
assert.match(color('order {\n    descending f }'), /tok-keyword">descending</);
assert.doesNotMatch(color('let descending = 2'), /tok-keyword">descending</);
assert.match(color('export syntax fragment term = expr'), /tok-keyword">fragment</);
assert.match(color('type Payload<T> = opaque'), /tok-keyword">opaque</);
assert.doesNotMatch(color('let opaque = 1'), /tok-keyword">opaque</);
assert.match(color('type Rows<T>= // source alias\n alias Array<T>'), /tok-keyword">alias</);
assert.doesNotMatch(color('let alias = 1\ntype One = Single\nlet n = alias'), /tok-keyword">alias</);
const typeRule = grammar.patterns.find(p => p.endCaptures?.[1]?.name === 'storage.modifier.ravel');
assert.ok(new RegExp(typeRule.begin).test('type Rows<K, V>='));
assert.equal(new RegExp(typeRule.end).exec(' alias Array<T>')[1], 'alias');
assert.equal(new RegExp(typeRule.end).exec(' Wrapped(Int)')[1], undefined);
assert.match(color('syntax foo { maybe=statements => maybe; }'), /tok-builtin">statements</);
assert.match(color('syntax choose [expr] { n=expr => n; }'), /tok-builtin">expr</);
assert.equal(color('pattern { n=int => int; }').match(/tok-builtin">int</g)?.length, 1);
assert.doesNotMatch(color('let match = 2\nlet pattern = match'), /tok-(?:keyword|builtin)">(match|pattern)</);
assert.doesNotMatch(color('let statements = 1'), /tok-builtin">statements</);
const alternateColor = src => highlight(src, 'rl', highlightVocabulary(alternate, fragmentTargets(alternate)));
assert.match(alternateColor('choose { prefer 1 }'), /tok-keyword">prefer</);
assert.doesNotMatch(alternateColor('order { descending f }'), /tok-builtin">order|tok-keyword">descending/);
const alternativeGrammar = await vscodeGrammar(tiny);
assert.ok(availableForm(alternativeGrammar, 'choose { prefer 1 }'));
assert.ok(!availableForm(alternativeGrammar, 'order { descending f }'));
assert.doesNotMatch(alternateColor('match value { n => n; }\npattern { int; }'), /tok-(?:keyword|builtin)">(match|pattern|int)</);
const nestedColor = src => highlight(src, 'rl', highlightVocabulary(nestedLibrary, fragmentTargets(nestedLibrary)));
assert.match(nestedColor('choose value { 1 }'), /tok-builtin">choose</);
assert.match(nestedColor('read { value=int; }'), /tok-builtin">int</);
function availableForm(grammar, source) {
    return grammar.patterns.some(p => !p.name && p.beginCaptures?.[1]?.name === 'support.function.ravel' && new RegExp(p.begin).test(source));
}
const visible = libraryCompletions({
    'api.rl': `import { internal } from "dep.rl"
export import { forwarded } from "dep.rl"
local let hidden = 0
let answer = 42
var ticks = 0
local type Secret = Hush
type Flag = Ready | Done
local syntax fragment alias = expr
local syntax hide { x=expr => x; }
local extension fn secret(var self: Flag) { 1 }
extension fn read(self: Flag) { 1 }
local fn utility() { 2 }
fn public_fn() { let inside = 0; utility() }`,
    'dep.rl': 'let internal = 1\nlet forwarded = 2',
}, 'api.rl').map(item => item.name).sort();
assert.deepEqual(visible, ['Done','Flag','Ready','answer','forwarded','public_fn','read','ticks']);
const forwarded = libraryCompletions({
    'api.rl': 'export import { Box, a, b } from "./box.rl"',
    'box.rl': `let (a, (_, b)) = (1, (2, 3))
local let (secret, hidden) = (0, 1)
extension fn read(self:Box) { self.value }
local extension fn other(self:Box) { self.value }
type Box = {value:Int}`,
}, 'api.rl');
assert.deepEqual(forwarded.map(item => item.name).sort(), ['Box','a','b','read']);
assert.ok(names('loc|').includes('local'));
assert.ok(names('let visible = 1\npart 1 = "value=\\(vis|)"').includes('visible'));
assert.deepEqual(names('let visible = 1\npart 1 = "value=\\(f(2)) vis|"'), []);
assert.deepEqual(names('let visible = 1\npart 1 = "value=\\\\(vis|)"'), []);
assert.ok(names('part 1 = 23 mo|').includes('mod'));
assert.match(color('digits ?? [0]'), /tok-operator">\?\?<\/span>/);
assert.equal(insert('digits ?|', '??', {explicit:false}), 'digits ?? |');
assert.equal(insert('digits ?|? [0]', '??'), 'digits ??| [0]');
assert.match(color('screen |> roll'), /tok-operator">\|&gt;<\/span>/);
assert.ok(moduleImports('import { |> } from "./ops.rl"')[0].names.includes('|>'));
assert.match(color('23 mod 10'), /tok-keyword">mod</);
assert.match(color('local let n = 1'), /tok-keyword">local</);
assert.match(color(String.raw`"hello \(f(42)) world"`), /tok-function">f<.*tok-number">42<.*tok-string"> world"/);
assert.doesNotMatch(color(String.raw`"hello \\(f(42)) world"`), /tok-function/);
const interpolation = grammar.patterns.find(rule => rule.name === 'string.quoted.double.ravel').patterns[0];
assert.ok(new RegExp(interpolation.begin).test('\\('));
assert.ok(!new RegExp(interpolation.begin).test('('));
const moduleScope = {sources: {
    'distance.rl': `local let unit = "m"
type Distance = { meters: Int }
extension fn display(self:Distance) { "walk" }
local extension fn hidden(self:Distance) { 0 }
syntax walk { x=expr => x; }
local fn helper() { 0 }
fn meters(n:Int) { n }`,
    'api.rl':'export import { Distance, walk } from "./distance.rl"',
    'dep.rl':'import { Distance } from "./distance.rl"\nlet id = 1',
}};
assert.deepEqual(names('import { | } from "./distance.rl"', moduleScope).sort(), ['Distance', 'display', 'meters', 'walk']);
assert.deepEqual(names('export import { | } from "./api.rl"', moduleScope).sort(), ['Distance', 'display', 'walk']);
assert.deepEqual(names('import { | } from "./dep.rl"', moduleScope), ['id']);
assert.deepEqual(names('import { meters, |, Distance } from "./distance.rl"', moduleScope).sort(), ['display', 'walk']);
assert.equal(insert('import { wa|lk } from "./distance.rl"', 'walk', moduleScope), 'import { walk| } from "./distance.rl"');
assert.equal(insert('import { dis| } from "./distance.rl"', 'display', moduleScope), 'import { display| } from "./distance.rl"');
assert.deepEqual(names('import { | } from "std/core/intrinsics.rl"', imports), []);
assert.deepEqual(names('import { | } from "std/core/output.rl"', imports).sort(), ['Debug','Display','Encode','debug','display','encode','print']);
assert.ok(names('[1].index_|').includes('index_of'));
assert.ok(!names('import { helper } from "./distance.rl"\nhel|', moduleScope).includes('helper'));
assert.deepEqual(names('local |'), ['let', 'var', 'fn', 'extension', 'type', 'concept', 'syntax']);
assert.deepEqual(names('local extension |'), ['fn']);
assert.ok(!names('fn f() { loc|').includes('local'));
assert.ok(names('extension fn bump(var self: T) { se|').includes('self'));
assert.ok(!names('extension fn bump(var self: T) { 0 }\nse|').includes('self'));
assert.equal(insert('part 1 = "walk \\|"', '\\(value)'), 'part 1 = "walk \\(|)"');
assert.equal(insert('part 1 = "walk \\|"', '\\(debug: value)'), 'part 1 = "walk \\(debug: |)"');
assert.deepEqual(names('part 1 = "walk \\\\|"'), []);
assert.deepEqual(names('part 1 = "walk \\|(3)"'), []);
assert.deepEqual(names('part 1 = #resource("input\\|")'), []);
assert.equal(insert('part 1 = "\\(deb|)"', 'debug'), 'part 1 = "\\(debug: |)"');
assert.equal(insert('part 1 = "\\(debug: x.dis|)"', 'display'), 'part 1 = "\\(debug: x.display()|)"');
assert.equal(insert('part 1 = "\\(f(deb|))"', 'debug'), 'part 1 = "\\(f(debug|))"');
assert.equal(color(String.raw`"\(f(1)) \("inner \(debug: 2)")"`).match(/tok-interpolation/g).length, 6);
assert.match(color(String.raw`"\(debug: 3)"`), /tok-keyword">debug</);
assert.doesNotMatch(color('let debug = 3\nfn f(debug: Int) { debug }'), /tok-keyword">debug</);
assert.doesNotMatch(highlight(String.raw`interpolation = "\(" expr ")" ;`, 'ebnf'), /tok-interpolation/);
assert.equal(new RegExp(interpolation.begin).exec('\\(debug: x)')[2], 'debug');
assert.equal(new RegExp(interpolation.begin).exec('\\(debug(x))')[2], undefined);
console.log('Completion, insertion, scope, resource path and highlighting checks passed.');
