// From the repository root, build the native binary and browser compiler first.
// Optional: RAVEL_BIN, RAVEL_COMPILER_WASM, RAVEL_CHROME, or a case filter argv[2].
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtemp, mkdir, readFile, readdir, rm, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {run} from '../web/compiler.mjs';
import {projects} from './conformance/projects.mjs';
import {generated} from './conformance/generated.mjs';
import {offlineBrowser} from './conformance/browser.mjs';

const bin = resolve(process.env.RAVEL_BIN || 'target/debug/ravel');
const compilerPath = resolve(process.env.RAVEL_COMPILER_WASM || 'target/wasm32-unknown-unknown/release/ravel_lang.wasm');

async function readLibrary(dir = 'std') {
    const files = {};
    for (const child of await readdir(dir, {withFileTypes:true})) {
        const path = dir + '/' + child.name;
        if (child.isDirectory()) Object.assign(files, await readLibrary(path));
        else if (child.name.endsWith('.rl')) files[path] = await readFile(path, 'utf8');
    }
    return files;
}

async function writeFiles(root, files) {
    for (const [path, text] of Object.entries(files)) {
        await mkdir(dirname(join(root,path)), {recursive:true});
        await writeFile(join(root,path), text);
    }
}

function cli(cwd, args) {
    const result = spawnSync(bin, args, {cwd, encoding:'utf8', timeout:30000});
    if (result.error) throw result.error;
    if (result.signal) throw Error('CLI exited on ' + result.signal);
    return result;
}

function cliOutput(result) {
    const raw = result.status === 0 ? result.stdout : result.stderr;
    try {
        const output = JSON.parse(raw);
        assert.equal(result.status === 0, !Object.hasOwn(output, 'error'), 'CLI status disagrees with result');
        return output;
    } catch (e) { throw Error('Invalid CLI result (' + result.status + '): ' + raw + '\n' + e.message); }
}

function validateSpan(span, files) {
    assert.ok(Object.hasOwn(files, span.path), 'Unknown span path ' + span.path);
    const lines = files[span.path].split(/\r?\n/);
    for (const point of [span.start, span.end]) {
        assert.ok(Array.isArray(point) && point.length === 2 && point.every(Number.isSafeInteger), 'Malformed span point');
        const [line, col] = point;
        assert.ok(line >= 1 && line <= lines.length && col >= 1 && col <= [...lines[line - 1]].length + 1,
            'Out-of-range span ' + JSON.stringify(span));
    }
    assert.ok(span.start[0] < span.end[0] || (span.start[0] === span.end[0] && span.start[1] <= span.end[1]),
        'Reversed span ' + JSON.stringify(span));
}

function check(result, oracle, files, resources) {
    if (!oracle.error) {
        assert.deepEqual(result, oracle);
        return result;
    }
    assert.deepEqual(Object.keys(result), ['error'], 'Failure must discard all parts');
    const {phase, code, message, source, data} = result.error;
    assert.equal(phase, oracle.error.phase);
    assert.equal(code, oracle.error.code);
    assert.ok(typeof message === 'string' && message.trim(), 'Missing diagnostic message');
    validateSpan(source, files);
    const expectedSource = oracle.error.source;
    if (expectedSource.path) assert.equal(source.path, expectedSource.path);
    if (expectedSource.line) assert.equal(source.start[0], expectedSource.line);
    if (oracle.error.data) {
        assert.ok(data, 'Missing data span');
        validateSpan(data, resources);
        assert.deepEqual({path:data.path, start:data.start, end:data.end}, oracle.error.data);
        assert.ok(typeof data.excerpt === 'string' && Array.isArray(data.expected) && data.expected.length > 0);
    }
    return {error: {phase, code, source, ...(data && {data})}};
}

async function testCase(test, defaultLibrary, browser) {
    const dir = await mkdtemp(join(tmpdir(), 'ravel-case-'));
    try {
        await writeFiles(dir, test.files);
        const library = test.library ?? defaultLibrary;
        const files = {...library, ...test.files};
        const stdFlags = [];
        if (test.library) {
            const custom = join(dir, 'library');
            await writeFiles(custom, library);
            stdFlags.push('--stdlib', join(custom, 'std'));
        }
        // There are no resources on disk at build time.
        const native = cli(dir, ['build', 'main.rl', '-o', 'program.wasm', ...stdFlags]);
        const page = await browser.test({files:test.files, library, resources:(test.runs || []).map(r => r.resources)});
        if (test.invalid) {
            assert.notEqual(native.status, 0, 'Native compiler accepted a program that must fail checking');
            assert.ok(page.error, 'Browser compiler accepted a program that must fail checking');
            const nativeBuild = check(cliOutput(native), test.invalid, files, {});
            const nativeRun = check(cliOutput(cli(dir, ['run','main.rl', ...stdFlags])), test.invalid, files, {});
            assert.deepEqual(nativeBuild, nativeRun, 'Native build and run diagnostics');
            assert.deepEqual(nativeBuild, check(page, test.invalid, files, {}), 'Native and browser compile diagnostics');
            return;
        }
        assert.equal(native.status, 0, native.stderr);
        assert.ok(page.results, JSON.stringify(page));
        assert.equal(page.results.length, test.runs.length);
        const bytes = await readFile(join(dir,'program.wasm'));
        assert.ok(WebAssembly.validate(bytes));
        const module = await WebAssembly.compile(bytes);
        assert.deepEqual(WebAssembly.Module.imports(module), []);
        for (const [index, input] of test.runs.entries()) {
            await writeFiles(dir, input.resources);
            const nativeResult = check(cliOutput(cli(dir, ['run','main.rl', ...stdFlags])), input.expect, files, input.resources);
            const emittedResult = check(await run(bytes, input.resources), input.expect, files, input.resources);
            const browserResult = check(page.results[index], input.expect, files, input.resources);
            assert.deepEqual(emittedResult, nativeResult, 'Native runner and native-emitted executable');
            assert.deepEqual(browserResult, nativeResult, 'Native runner and offline browser compiler/executable');
            for (const path of Object.keys(input.resources)) await rm(join(dir,path));
        }
    } finally { await rm(dir, {recursive:true, force:true}); }
}

const selected = [...await projects(), ...generated()].filter(test => !process.argv[2] || (test.id + ' ' + test.title).includes(process.argv[2]));
assert.ok(selected.length, 'No projects match ' + process.argv[2]);
const library = await readLibrary();
const hash = createHash('sha256');
for (const path of Object.keys(library).sort()) hash.update(path).update('\0').update(library[path]).update('\0');
const pkg = await readFile('Cargo.toml', 'utf8');
const version = /^version\s*=\s*"([^"]+)"/m.exec(pkg)?.[1];
const browser = await offlineBrowser(compilerPath);
console.log(`Ravel ${version} | std sha256:${hash.digest('hex')} | ${process.platform}/${process.arch} | Node ${process.version} | offline ${browser.version}`);
let failed = 0;
try {
    for (const test of selected) {
        const name = test.id + ' ' + test.title;
        try { await testCase(test, library, browser); console.log('PASS ' + name); }
        catch (error) { failed++; console.error('FAIL ' + name + '\n' + error.message); }
    }
} finally { await browser.close(); }
console.log(`${selected.length - failed}/${selected.length} projects passed`);
if (failed) process.exitCode = 1;
