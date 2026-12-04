import {readLibrary} from './stdlib.mjs';
import assert from 'node:assert/strict';
import {readFile, mkdtemp, rm} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {compile, debug, run} from '../web/compiler.mjs';

const compiler = await WebAssembly.compile(await readFile('target/wasm32-unknown-unknown/release/ravel_lang.wasm'));
const path = 'examples/integers/main.rl';
const entry = 'main.rl';
const prelude = await readLibrary();
const result = await compile(compiler, entry, await readFile(path,'utf8'), prelude);
assert.ok(result.module, JSON.stringify(result.error));
const expected = JSON.parse(execFileSync('cargo',['run','--quiet','--','run',path],{encoding:'utf8'}));
const directory = await mkdtemp(join(tmpdir(),'ravel-'));
try {
    const path = join(directory,'test.wasm');
    execFileSync('cargo',['run','--quiet','--','build','examples/integers/main.rl','-o',path]);
    assert.deepEqual(new Uint8Array(await readFile(path)), result.module);
    assert.deepEqual(WebAssembly.Module.imports(await WebAssembly.compile(result.module)), []);
    assert.deepEqual(await run(result.module),expected);
    assert.deepEqual(await run(result.module,{ignored:'x'.repeat(100000)}),expected);
    assert.equal((await compile(compiler,entry,'part 1 = missing',prelude)).error.code,'type');
} finally {await rm(directory,{recursive:true,force:true});}
const trace = `print("🍐é".index_of('é')!)\nprint("done")\nfail("stop")`;
const traced = await compile(compiler, entry, trace, prelude);
assert.ok(traced.module, JSON.stringify(traced.error));
const failure = await run(traced.module);
assert.equal(failure.error.code, 'requirement');
assert.deepEqual(failure.error.printed, ['1', 'done']);
const stop = await debug(compiler, entry, trace, prelude, {}, {mode:'continue', breakpoints:[{path:entry, line:2}]});
assert.deepEqual(stop.printed, ['1']);
const end = await debug(compiler, entry, trace, prelude, {}, {mode:'continue', after:stop.paused.index});
assert.deepEqual(end, failure);
const debugSources = {'main.rl': 'var n = 1\nwhile n < 3 {\n  n += 1\n}\npart 1 = n'};
const step = command => debug(compiler, entry, debugSources, prelude, {}, command);
const start = await step({});
assert.equal(start.paused.index, 1);
assert.deepEqual(start.paused.source.start, [1, 1]);
const breakpoint = {path: entry, line: 3};
const firstHit = (await step({mode:'continue', after:start.paused.index, breakpoints:[breakpoint]})).paused;
assert.equal(firstHit.reason, 'breakpoint');
assert.deepEqual(firstHit.locals, [{name:'n', mutable:true, value:'1'}]);
const secondHit = (await step({mode:'continue', after:firstHit.index, breakpoints:[breakpoint]})).paused;
assert.deepEqual(secondHit.locals, [{name:'n', mutable:true, value:'2'}]);
assert.deepEqual(await step({mode:'continue', after:secondHit.index}), {parts:[{label:'1', value:{Int:'3'}}]});
assert.equal((await debug(compiler, entry, 'part 1 = missing', prelude)).error.phase, 'compile');
assert.deepEqual(await debug(compiler, entry, '', prelude), {parts:[]});
const calls = {
    'main.rl': 'import { twice } from "./math.rl"\nlet repeat = { x => twice(x) + twice(x) }\npart 1 = repeat(3)',
    'math.rl': 'fn twice(x) {\n  x + x\n}',
};
const breaks = [
    {path:'main.rl', line:1}, // An import has no execution site.
    {path:'math.rl', line:1}, // Function declarations are initialized before statements.
    {path:'std/prelude.rl', line:1},
    {path:'math.rl', line:2},
];
let after = 0;
for (let hit = 0; hit < 2; hit++) {
    const {paused} = await debug(compiler, entry, calls, prelude, {}, {mode:'continue', after, breakpoints:breaks});
    assert.equal(paused.reason, 'breakpoint');
    assert.equal(paused.source.path, 'math.rl');
    assert.deepEqual(paused.source.start, [2,3]);
    assert.deepEqual(paused.locals.find(v => v.name === 'x'), {name:'x', value:'3', mutable:false});
    assert.ok(paused.index > after);
    after = paused.index;
}
const completed = await debug(compiler, entry, calls, prelude, {}, {mode:'continue', after, breakpoints:breaks});
assert.deepEqual(completed, {parts:[{label:'1', value:{Int:'12'}}]});
console.log('Native and Wasm compiler parity and interactive debugger checks passed.');
