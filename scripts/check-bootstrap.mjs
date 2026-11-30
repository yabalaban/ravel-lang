import assert from 'node:assert/strict';
import {readFile, mkdtemp, rm} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {compile, run} from '../web/compiler.mjs';

const compiler = await WebAssembly.compile(await readFile('target/wasm32-unknown-unknown/release/ravel_lang.wasm'));
const path = 'examples/integers/main.rl';
const entry = 'main.rl';
const prelude = await readFile('std/prelude.rl', 'utf8');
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
console.log('Native and Wasm compiler parity passed.');
