import {readLibrary} from './stdlib.mjs';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {highlight} from '../site/highlight.mjs';
import {completions, libraryCompletions} from '../ide/completion.mjs';

const library = libraryCompletions({...await readLibrary(), 'std/other.rl': 'export fn hidden_helper() { 1 }'});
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
assert.ok(!names('sca|').includes('scan'));
assert.equal(insert('ord|', 'order'), 'order { | }');
assert.equal(query('xs.ran|').items[0].label, 'rank(ordering, first?:)');
assert.equal(insert('matc|', 'matching'), 'matching { | }');
assert.equal(insert('syntax pair { x=expr => x; }\npai|', 'pair'), 'syntax pair { x=expr => x; }\npair { | }');
assert.ok(names('Itera|').includes('Iterable'));
const windows = query('xs.wi|', {explicit: false}).items[0];
assert.equal(windows.label, 'windows(k)');
assert.equal(windows.kind, 'method');
assert.equal(query('turns.fo|', {explicit: false}).items[0].label, 'fold(seed, step)');
assert.equal(query('xs.sor|').items[0].label, 'sort(key?:, first?:)');
assert.equal(query('c.most_|').items[0].label, 'most_common(n?)');
assert.equal(query('c.least_|').items[0].label, 'least_common(n?)');
assert.equal(query('counte|').items[0].label, 'counter(xs)');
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
assert.equal(query('xs.ma|').items[0].label, 'map(transform)');

assert.equal(insert('#resource("in|', 'input.txt'), '#resource("input.txt")|');
assert.equal(insert('#resource("in|").parse { int }', 'input.txt'), '#resource("input.txt|").parse { int }');
assert.equal(insert('#resource("in|) + 1', 'input.txt'), '#resource("input.txt"|) + 1');
assert.equal(insert('#resource("./da|")', 'data/readings.txt'), '#resource("./data/readings.txt|")');
assert.equal(insert('#resource("|")', '../input.txt', {path:'lib/read.rl'}), '#resource("../input.txt|")');
assert.equal(insert('#resource("da|")', 'data/part"2".txt'), '#resource("data/part\\"2\\".txt|")');

assert.deepEqual(names('// #resource("in|'), []);
assert.deepEqual(names('let unused = "some // win|'), []);
assert.deepEqual(names('let c = \'w|\''), []);
assert.deepEqual(names('let s = "\\"pattern\\" wi|'), []);

assert.equal(query('fn take(_ xs, first n: Int) { n }\nta|').items[0].label, 'take(xs, first:)');
assert.ok(names('fn take(_ xs, first n: Int) { n|').includes('n'));
assert.ok(!names('fn take(_ xs, first n: Int) { fi|').includes('first'));
const locals = 'import { score } from "./score.rl"\nlet readings = [1]\nfn count(start: Int) {\nfor item in readings {\nlet tmp = item\n}\n';
assert.ok(names(locals + 'sc|').includes('score'));
assert.ok(names(locals + 'st|').includes('start'));
assert.ok(!names(locals + 'tm|').includes('tmp'));
assert.ok(!names(locals + 'it|').includes('item'));
assert.ok(!names(locals + '}\nst|').includes('start'));
assert.ok(names('for case Some(value) in values { va|').includes('value'));
assert.ok(names('let grammophone = 2\nlet g = pattern { li|').includes('lines'));
assert.equal(insert('syntax csv { field=pattern => field; }\nlet g = pattern { cs|', 'csv'), 'syntax csv { field=pattern => field; }\nlet g = pattern { csv { | }');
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
assert.ok(names('let f = x => x|').includes('x'));
assert.ok(!names('let f = x => x + 1\npart 1 = x|').includes('x'));
assert.ok(names('let f = (x, y) => { let a = 2\n x|').includes('x'));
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
assert.equal(insert('xs.sort(fi|rst: 2)', 'first'), 'xs.sort(first|: 2)');
assert.ok(!names('xs.sort(first: 2, fi|)').includes('first'));
assert.ok(!names('xs.sort(key: fi|)').includes('first'));
assert.equal(insert('dijkstra(start, moves, go|)', 'goal'), 'dijkstra(start, moves, goal: |)');
assert.equal(insert('xs.sort(key: f({x: 1}, 2), fi|)', 'first'), 'xs.sort(key: f({x: 1}, 2), first: |)');
const method = 'type Bag = { n: Int }\nextension fn scale(self: Bag, by factor: Int) { self.n * factor }\n';
assert.equal(query(method + 'b.sca|').items[0].label, 'scale(by:)');
assert.ok(!names(method + 'sca|').includes('scale'));
assert.equal(insert(method + 'b.scale(by|)', 'by'), method + 'b.scale(by: |)');
assert.ok(query('gra|').items.some(i => i.name === 'graph' && i.insert === 'graph {  }'));

// Exercise both shipped highlighters with the same source fragments.
const grammar = JSON.parse(await readFile(new URL('../editors/vscode/ravel.tmLanguage.json', import.meta.url)));
for (const [source, token, html, scope] of [
    ['xs.select {', 'select', 'builtin', 'support.function'],
    ['order {', 'order', 'builtin', 'support.function'],
    ['matching {', 'matching', 'builtin', 'support.function'],
    ['sum(xs)', 'sum', 'builtin', 'support.function'],
    ['readonly fn', 'readonly', 'keyword', 'keyword.control'],
    ['first: 2', 'first', 'parameter', 'variable.parameter'],
]) {
    assert.ok(highlight(source).includes(`class="tok-${html}">${token}</span>`), source);
    const fragment = source.slice(source.indexOf(token));
    const rule = grammar.patterns.find(p => new RegExp('^(?:' + (p.match ?? p.begin) + ')').test(fragment));
    assert.equal(rule?.name ?? rule?.beginCaptures?.[1]?.name, scope + '.ravel', source);
}
const orderRule = grammar.patterns.find(p => p.endCaptures?.[1]?.name === 'keyword.other.order.ravel');
assert.ok(new RegExp(orderRule.begin).test('order {'));
assert.equal(new RegExp(orderRule.end).exec('    descending f')[1], 'descending');
assert.match(highlight('order {\n    descending f }'), /tok-keyword">descending</);
assert.doesNotMatch(highlight('let descending = 2'), /tok-keyword">descending</);
console.log('Completion, insertion, scope, resource path and highlighting checks passed.');
